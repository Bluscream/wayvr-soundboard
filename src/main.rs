//! `wayvr-soundboard`: a soundboard panel for WayVR that plays into a PipeWire virtual mic.

mod install;
mod paths;
mod pw;
mod wizard;

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use log::{info, warn};
use wayvr_soundboard_core::{
    Channel, Config, Icon, PanelSpec, Setting, Volume, Volumes, list, panel_registration, render,
    render_settings, scan,
};

use crate::paths::{PANEL, Paths, write_file, write_owned};

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Set up the virtual mic, the config and the WayVR panels. Asks for anything not given as
    /// an option (unless --yes or not run in a terminal). Safe to re-run; also upgrades.
    Install {
        /// Folder to scan for sounds (repeatable). Subfolders become tabs.
        #[arg(long = "sounds", value_name = "FOLDER")]
        sound_dirs: Vec<PathBuf>,
        /// Other WayVR custom panel to keep registered, e.g. your own `actions` (repeatable).
        #[arg(long = "extra-panel", value_name = "NAME")]
        extra_panels: Vec<String>,
        /// Do not add any of your other WayVR panels (ones already in the config stay).
        #[arg(long, conflicts_with = "extra_panels")]
        no_extra_panels: bool,
        /// Split big tabs into pages of this many buttons.
        #[arg(long, value_name = "N", conflicts_with = "no_paging")]
        page_size: Option<usize>,
        /// Show every tab on one page (the default).
        #[arg(long)]
        no_paging: bool,
        /// Make this app record from the soundboard mic (repeatable), e.g. `VRChat.exe`.
        #[arg(long = "route", value_name = "APP", conflicts_with = "no_route")]
        routes: Vec<String>,
        /// Do not route any app.
        #[arg(long)]
        no_route: bool,
        /// Do not ask anything; use the options given and defaults for the rest.
        #[arg(long, short = 'y', overrides_with = "yes")]
        yes: bool,
    },
    /// Remove the virtual mic, the panel and all app routes.
    Uninstall {
        /// Also delete ~/.config/wayvr-soundboard (folders, volume).
        #[arg(long)]
        purge: bool,
    },
    /// Rescan the sound folders and rewrite the WayVR panel.
    Scan,
    /// Play a sound by panel id or file path (to your speakers and the virtual mic).
    Play {
        /// A panel button id, or a path to an audio file (use `./123` for a file named `123`).
        #[arg(value_name = "ID|FILE")]
        target: String,
        /// Panel generation the id belongs to; set by the panel's buttons so that an outdated
        /// panel cannot play the wrong sound.
        #[arg(long = "gen", value_name = "N", hide = true)]
        generation: Option<u64>,
    },
    /// Stop every soundboard sound.
    Stop,
    /// Show or change the volumes: `vol` shows both, `vol send up`, `vol listen 80`, …
    Vol {
        /// `send` (into the mic: what others hear) or `listen` (your speakers). Omit to show both.
        channel: Option<String>,
        /// `up`, `down`, `get` or a percentage.
        #[arg(default_value = "get")]
        change: String,
    },
    /// Change a setting (as the settings panel does), e.g. `set page_size 30`, `set page_size off`.
    Set {
        /// `page_size`, `volume_step`, `volume_max` or `label_max_chars`.
        key: String,
        value: String,
    },
    /// Open `config` (config.toml) or `sounds` (the first sound folder) on the desktop.
    Open { what: String },
    /// Make an app record from "VR Soundboard Mic" (e.g. `VRChat.exe`), now and from the next login.
    Route {
        /// The app's PipeWire node name, as listed by `wpctl status` under Streams.
        app: String,
    },
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .format_timestamp(None)
        .init();
    let cli = Cli::parse();
    // WayVR sends SIGUSR1 when a button is pressed again while its command still runs. Only
    // `play` gives that a meaning (stop); for scan/vol/stop it must not kill a half-done run.
    if !matches!(cli.command, Cmd::Play { .. }) {
        signal_hook::flag::register(
            signal_hook::consts::SIGUSR1,
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        )
        .context("cannot install the SIGUSR1 handler")?;
    }
    let paths = Paths::from_env()?;
    match cli.command {
        Cmd::Install {
            sound_dirs,
            extra_panels,
            no_extra_panels,
            page_size,
            no_paging,
            routes,
            no_route,
            yes,
        } => {
            let answers = wizard::resolve(
                &paths,
                &wizard::Flags {
                    sound_dirs,
                    extra_panels,
                    no_extra_panels,
                    page_size,
                    no_paging,
                    routes,
                    no_route,
                    yes,
                },
            )?;
            let mut cfg = install::install(
                &paths,
                install::InstallOptions {
                    sound_dirs: answers.sound_dirs,
                    extra_panels: answers.extra_panels,
                },
            )?;
            if answers.paging.apply(&mut cfg) {
                write_file(&paths.config_file(), &cfg.to_toml()?)?;
            }
            do_scan(&paths, &cfg)?;
            for app in &answers.routes {
                install::route(&paths, app)?;
            }
            print_next_steps();
        }
        Cmd::Uninstall { purge } => install::uninstall(&paths, purge)?,
        Cmd::Scan => do_scan(&paths, &Config::load(&paths.config_file())?)?,
        Cmd::Play { target, generation } => {
            let file = resolve_target(&paths, &target, generation)?;
            pw::play(&file, current_volumes(&paths)?)?;
        }
        Cmd::Stop => info!("stopped {} sound(s)", pw::stop_all()),
        Cmd::Vol { channel, change } => volume(&paths, channel.as_deref(), &change)?,
        Cmd::Route { app } => install::route(&paths, &app)?,
        Cmd::Set { key, value } => set(&paths, &key, &value)?,
        Cmd::Open { what } => open(&paths, &what)?,
    }
    Ok(())
}

/// The path the panel buttons should call. Package managers install into versioned folders
/// (`Cellar/wayvr-soundboard/0.1.0/bin`, `/nix/store/<hash>-…`) that vanish on upgrade, so a
/// `PATH` entry that links to this same binary is preferred over the resolved path.
fn stable_exe() -> Result<PathBuf> {
    let exe = std::env::current_exe().context("cannot determine this program's path")?;
    let real = std::fs::canonicalize(&exe).unwrap_or_else(|_| exe.clone());
    let name = exe
        .file_name()
        .context("program path has no file name")?
        .to_owned();
    let on_path = std::env::var_os("PATH")
        .map(|p| {
            std::env::split_paths(&p)
                .map(|d| d.join(&name))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
        .into_iter()
        .find(|cand| std::fs::canonicalize(cand).is_ok_and(|c| c == real));
    if on_path.is_none() && real.starts_with("/nix/store") {
        warn!(
            "running from {} without a PATH entry: the panel would break when the Nix store is \
             garbage-collected. Install it with `nix profile install` instead of `nix run`.",
            real.display()
        );
    }
    Ok(on_path.unwrap_or(real))
}

fn do_scan(paths: &Paths, cfg: &Config) -> Result<()> {
    if cfg.sound_dirs.is_empty() {
        bail!("no sound folder configured; run `wayvr-soundboard install --sounds <FOLDER>`");
    }
    let lib = scan(&cfg.sound_dirs, &cfg.split_dirs)?;
    let exe = stable_exe()?;
    let icon_dir = paths.icon_dir();
    for icon in Icon::ALL {
        write_file(&icon_dir.join(icon.file_name()), &icon.svg())?;
    }
    let spec = PanelSpec::new(PANEL, &exe, current_volumes(paths)?, cfg.label_max_chars)?
        .with_page_size(cfg.page_size)
        .with_icon_dir(&icon_dir);
    let (list_text, generation) = list::render(&lib);
    let spec = spec.with_generation(generation);
    // Buttons of a panel WayVR has not reloaded yet carry the old generation; `play` refuses
    // them against the new list instead of playing a different sound.
    write_owned(&paths.panel_xml(), &render(&lib, &spec))?;
    write_file(&paths.sound_list(), &list_text)?;
    let settings = spec.settings_panel();
    write_owned(
        &paths.settings_xml(),
        &render_settings(cfg, &spec, &settings),
    )?;
    write_owned(
        &paths.panel_registration(),
        &panel_registration(&[PANEL, &settings], &cfg.extra_panels),
    )?;
    info!(
        "{} sounds in {} tabs -> {} (press Reload in the panel; restart WayVR the first time)",
        lib.len(),
        lib.tabs.len(),
        paths.panel_xml().display()
    );
    Ok(())
}

fn set(paths: &Paths, key: &str, value: &str) -> Result<()> {
    let setting = Setting::parse(key).with_context(|| {
        let keys: Vec<&str> = Setting::ALL.iter().map(|s| s.key()).collect();
        format!("unknown setting {key:?}; one of {}", keys.join(", "))
    })?;
    let old = Config::load(&paths.config_file())?;
    if old.sound_dirs.is_empty() {
        bail!("no sound folder configured; run `wayvr-soundboard install` first");
    }
    let mut cfg = old.clone();
    setting.apply(&mut cfg, value)?;
    // Only rewrite (and lose hand-written comments) when the value really changes.
    if cfg != old {
        write_file(&paths.config_file(), &cfg.to_toml()?)?;
        do_scan(paths, &cfg)?;
    }
    let shown = setting.display(&cfg);
    pw::set_panel_text(&format!("{PANEL}-settings"), &setting.label_id(), &shown);
    println!("{} = {shown}", setting.key());
    Ok(())
}

fn open(paths: &Paths, what: &str) -> Result<()> {
    let target = match what {
        "config" => paths.config_file(),
        "sounds" => Config::load(&paths.config_file())?
            .sound_dirs
            .into_iter()
            .next()
            .context("no sound folder configured")?,
        other => bail!("cannot open {other:?}; use `config` or `sounds`"),
    };
    let status = std::process::Command::new("xdg-open")
        .arg(&target)
        .status()
        .context("cannot run xdg-open")?;
    if !status.success() {
        bail!("xdg-open {} failed ({status})", target.display());
    }
    Ok(())
}

fn resolve_target(paths: &Paths, target: &str, generation: Option<u64>) -> Result<PathBuf> {
    let Ok(id) = target.parse::<usize>() else {
        return Ok(PathBuf::from(target));
    };
    let text = std::fs::read_to_string(paths.sound_list())
        .context("no sound list yet; run `wayvr-soundboard scan`")?;
    Ok(list::lookup(&text, id, generation)?)
}

fn current_volumes(paths: &Paths) -> Result<Volumes> {
    let max = Config::load(&paths.config_file())?.volume_max;
    let legacy = std::fs::read_to_string(paths.legacy_volume_file())
        .map_or(Volume::DEFAULT, |s| Volume::parse_state(&s, max));
    let read = |ch| {
        std::fs::read_to_string(paths.volume_file(ch))
            .map_or(legacy, |s| Volume::parse_state(&s, max))
    };
    Ok(Volumes {
        send: read(Channel::Send),
        listen: read(Channel::Listen),
    })
}

fn volume(paths: &Paths, channel: Option<&str>, change: &str) -> Result<()> {
    let Some(name) = channel else {
        let now = current_volumes(paths)?;
        println!(
            "send {}\nlisten {}",
            now.send.percent(),
            now.listen.percent()
        );
        return Ok(());
    };
    match Channel::parse(name) {
        Some(ch) => change_volume(paths, ch, change),
        // 0.1 form `vol up|down|N` (old panels, scripts): applies to both volumes.
        None if change == "get" => {
            for ch in Channel::ALL {
                change_volume(paths, ch, name)?;
            }
            Ok(())
        }
        None => bail!("{name:?} is not a volume; use `send` or `listen`"),
    }
}

fn change_volume(paths: &Paths, ch: Channel, change: &str) -> Result<()> {
    let cfg = Config::load(&paths.config_file())?;
    let cur = current_volumes(paths)?.get(ch);
    let new = match change {
        "get" => {
            println!("{}", cur.percent());
            return Ok(());
        }
        "up" => cur.up(cfg.volume_step, cfg.volume_max),
        "down" => cur.down(cfg.volume_step),
        n => Volume::new(
            n.parse()
                .with_context(|| format!("{n:?} is not up, down, get or a number"))?,
            cfg.volume_max,
        ),
    };
    write_file(&paths.volume_file(ch), &format!("{}\n", new.percent()))?;
    pw::apply_volume_live(ch, new)?;
    println!("{} {}", ch.name(), new.percent());
    Ok(())
}

fn print_next_steps() {
    println!(
        "\nNext steps:\n\
         1. Restart WayVR once so it loads the \"{PANEL}\" panel.\n\
         2. Open it with a watch button: <Button macro=\"button_style\" _press=\"::OverlayToggle {PANEL}\">…</Button>\n\
         3. Pick \"VR Soundboard Mic\" as the microphone in your apps, or run\n   \
            `wayvr-soundboard route VRChat.exe` to switch an app automatically.\n\
         Never make \"VR Soundboard Mic\" your system default mic: it mixes in the default mic and would feed back."
    );
}
