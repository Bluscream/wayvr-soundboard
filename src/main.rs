//! `wayvr-soundboard`: a soundboard panel for WayVR that plays into a PipeWire virtual mic.

mod install;
mod paths;
mod pw;

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use log::{info, warn};
use wayvr_soundboard_core::{
    Channel, Config, PanelSpec, Volume, Volumes, list, panel_registration, render, scan,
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
    /// Set up the virtual mic, the config and the WayVR panel. Safe to re-run (upgrades too).
    Install {
        /// Folder to scan for sounds (repeatable). Subfolders become tabs.
        #[arg(long = "sounds", value_name = "FOLDER")]
        sound_dirs: Vec<PathBuf>,
        /// Other WayVR custom panel to keep registered, e.g. your own `actions` (repeatable).
        #[arg(long = "extra-panel", value_name = "NAME")]
        extra_panels: Vec<String>,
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
        } => {
            let cfg = install::install(
                &paths,
                install::InstallOptions {
                    sound_dirs,
                    extra_panels,
                },
            )?;
            do_scan(&paths, &cfg)?;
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
    let spec = PanelSpec::new(PANEL, &exe, current_volumes(paths)?, cfg.label_max_chars)?
        .with_page_size(cfg.page_size);
    let (list_text, generation) = list::render(&lib);
    let spec = spec.with_generation(generation);
    // Buttons of a panel WayVR has not reloaded yet carry the old generation; `play` refuses
    // them against the new list instead of playing a different sound.
    write_owned(&paths.panel_xml(), &render(&lib, &spec))?;
    write_file(&paths.sound_list(), &list_text)?;
    write_owned(
        &paths.panel_registration(),
        &panel_registration(PANEL, &cfg.extra_panels),
    )?;
    info!(
        "{} sounds in {} tabs -> {} (press Reload in the panel; restart WayVR the first time)",
        lib.len(),
        lib.tabs.len(),
        paths.panel_xml().display()
    );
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
    let cfg = Config::load(&paths.config_file())?;
    let now = current_volumes(paths)?;
    let Some(name) = channel else {
        println!(
            "send {}\nlisten {}",
            now.send.percent(),
            now.listen.percent()
        );
        return Ok(());
    };
    let ch = Channel::parse(name)
        .with_context(|| format!("{name:?} is not a volume; use `send` or `listen`"))?;
    let cur = now.get(ch);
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
    println!("{}", new.percent());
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
