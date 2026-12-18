//! `install`, `uninstall` and `route`: writing and removing the files that wire the
//! soundboard into PipeWire, WirePlumber, systemd and WayVR.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use log::{info, warn};
use wayvr_soundboard_core::{Config, MARKER};

use crate::paths::{Paths, UNIT, remove_owned, write_file, write_owned};
use crate::pw;

const PIPEWIRE_CONF: &str = include_str!("../assets/wayvr-soundboard.conf");
const UNIT_TEMPLATE: &str = include_str!("../assets/wayvr-soundboard-mic.service");

pub struct InstallOptions {
    pub sound_dirs: Vec<PathBuf>,
    pub extra_panels: Vec<String>,
}

fn systemctl(args: &[&str]) -> Result<()> {
    let status = Command::new("systemctl")
        .arg("--user")
        .args(args)
        .status()
        .context("cannot run systemctl")?;
    if !status.success() {
        bail!("systemctl --user {} failed ({status})", args.join(" "));
    }
    Ok(())
}

/// Absolute path of the `pipewire` binary on `PATH`. systemd needs an absolute path, and it
/// is not `/usr/bin` everywhere (NixOS keeps it in the profile).
fn pipewire_binary() -> Result<PathBuf> {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .map(|d| d.join("pipewire"))
        .find(|c| c.is_file())
        .context("the `pipewire` program was not found on PATH; is PipeWire installed?")
}

fn unit_file(pipewire: &Path) -> String {
    UNIT_TEMPLATE.replace("@PIPEWIRE@", &pipewire.to_string_lossy())
}

/// Other WayVR `conf.d` files that also set `custom_panels`; WayVR keeps only one list, so
/// their panels would silently disappear.
fn competing_panel_lists(paths: &Paths) -> Vec<PathBuf> {
    let ours = paths.panel_registration();
    let Ok(entries) = std::fs::read_dir(paths.wayvr_dir.join("conf.d")) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| *p != ours)
        .filter(|p| std::fs::read_to_string(p).is_ok_and(|t| t.contains("custom_panels")))
        .collect()
}

/// Writes the config (merging new folders/panels into an existing one), the PipeWire config
/// and the systemd unit, and (re)starts the virtual mic only when something changed.
pub fn install(paths: &Paths, opts: InstallOptions) -> Result<Config> {
    let mut cfg = Config::load(&paths.config_file())?;
    for dir in opts.sound_dirs {
        let dir = std::fs::canonicalize(&dir)
            .with_context(|| format!("sound folder {} not found", dir.display()))?;
        if !cfg.sound_dirs.contains(&dir) {
            cfg.sound_dirs.push(dir);
        }
    }
    for p in opts.extra_panels {
        if !cfg.extra_panels.contains(&p) {
            cfg.extra_panels.push(p);
        }
    }
    if cfg.sound_dirs.is_empty() {
        bail!("no sound folder configured; pass --sounds <FOLDER>");
    }
    let unit = unit_file(&pipewire_binary()?);
    // Only rewritten when the merged result differs, so hand edits (and comments) survive
    // a plain re-run.
    if !paths.config_file().exists() || Config::load(&paths.config_file())? != cfg {
        write_file(&paths.config_file(), &cfg.to_toml()?)?;
    }
    let changed =
        write_owned(&paths.pipewire_conf, PIPEWIRE_CONF)? | write_owned(&paths.unit_file, &unit)?;
    systemctl(&["daemon-reload"])?;
    systemctl(&["enable", UNIT])?;
    if changed {
        // restart, not start: an upgrade must pick up a changed PipeWire config.
        systemctl(&["restart", UNIT])?;
        info!("virtual mic service {UNIT} (re)started");
    } else {
        systemctl(&["start", UNIT])?;
        info!("virtual mic service {UNIT} is running (unchanged)");
    }
    for other in competing_panel_lists(paths) {
        warn!(
            "{} also sets custom_panels; WayVR keeps only one list. Move its panels into \
             extra_panels in {} so they keep working.",
            other.display(),
            paths.config_file().display()
        );
    }
    Ok(cfg)
}

/// Removes everything `install`, `scan` and `route` created; files without the
/// [`MARKER`] are left alone. The config folder is kept unless `purge` is set.
pub fn uninstall(paths: &Paths, purge: bool) -> Result<()> {
    let stopped = pw::stop_all();
    if stopped > 0 {
        info!("stopped {stopped} playing sound(s)");
    }
    if let Err(e) = systemctl(&["disable", "--now", UNIT]) {
        warn!("{e:#}");
    }
    let mut files = vec![
        paths.unit_file.clone(),
        paths.pipewire_conf.clone(),
        paths.panel_xml(),
        paths.settings_xml(),
        paths.panel_registration(),
    ];
    files.extend(route_rules(paths));
    for f in files {
        remove_owned(&f)?;
    }
    if let Err(e) = systemctl(&["daemon-reload"]) {
        warn!("{e:#}");
    }
    info!("apps routed to the soundboard mic fall back to your default mic after a restart");
    if purge && paths.config_dir.exists() {
        std::fs::remove_dir_all(&paths.config_dir)
            .with_context(|| format!("cannot remove {}", paths.config_dir.display()))?;
        info!("removed {}", paths.config_dir.display());
    }
    Ok(())
}

fn route_rules(paths: &Paths) -> Vec<PathBuf> {
    paths
        .route_dirs()
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            let named = p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("60-wayvr-soundboard-"));
            named && p.extension().is_some_and(|e| e == "conf")
        })
        .collect()
}

/// File-name-safe form of an application's node name (`VRChat.exe` -> `vrchat-exe`).
fn slug(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    s.trim_matches('-').to_owned()
}

/// Node names go into a quoted SPA-JSON string; anything that could break out of it, or
/// that would have to be altered to fit, is refused rather than silently changed.
pub(crate) fn validate_app_name(name: &str) -> Result<()> {
    let bad = name.is_empty()
        || name
            .chars()
            .any(|c| c.is_control() || c == '"' || c == '\\');
    if bad || slug(name).is_empty() {
        bail!("invalid application name {name:?}");
    }
    Ok(())
}

/// Rule giving the app's streams the virtual mic as their target. `section` is
/// `pulse.rules` (pipewire-pulse) or `stream.rules` (native clients); both share the syntax.
/// The match has to be on `application.name` alone (`media.class` is not known yet when the
/// rules are applied), so the app's playback streams get the target too; tested: WirePlumber
/// cannot link playback to a source and keeps them on the default output.
fn route_rule(section: &str, app: &str) -> String {
    format!(
        "# {MARKER}: {app} records from \"VR Soundboard Mic\".\n\
         {section} = [\n  {{\n    matches = [ {{ application.name = \"{app}\" }} ]\n    \
         actions = {{ update-props = {{ target.object = \"{}\" }} }}\n  }}\n]\n",
        pw::MIC_SOURCE
    )
}

/// Makes `app` (e.g. `VRChat.exe`) record from the virtual mic: immediately if it is
/// recording right now, and whenever it starts once pipewire-pulse / the app's PipeWire
/// client have re-read their config (usually from the next login).
pub fn route(paths: &Paths, app: &str) -> Result<()> {
    validate_app_name(app)?;
    let name = Paths::route_file_name(&slug(app));
    let [pulse_dir, client_dir] = paths.route_dirs();
    write_owned(&pulse_dir.join(&name), &route_rule("pulse.rules", app))?;
    write_owned(&client_dir.join(&name), &route_rule("stream.rules", app))?;
    info!("saved the route for {app}; it applies to new streams from your next login");
    match pw::route_live(app)? {
        0 => info!("{app} is not recording right now; it is switched when it next starts"),
        n => info!("{app} is recording from VR Soundboard Mic now ({n} stream(s))"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slug("VRChat.exe"), "vrchat-exe");
        assert_eq!(slug("Discord"), "discord");
        assert_eq!(slug("../x"), "x");
    }

    #[test]
    fn app_names_are_validated_not_rewritten() {
        assert!(validate_app_name("VRChat.exe").is_ok());
        // Regression: quotes were stripped (matching a different app) and newlines passed.
        for bad in ["VRC\"hat", "a\\b", "a\nb", "", "..."] {
            assert!(validate_app_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn rules_target_mic_by_application_name() {
        // Regression: a WirePlumber `stream.rules` file never set the target; the rules must
        // go to pipewire-pulse (`pulse.rules`) and native clients (`stream.rules`).
        for section in ["pulse.rules", "stream.rules"] {
            let r = route_rule(section, "VRChat.exe");
            assert!(r.contains(&format!("{section} = [")), "{r}");
            assert!(r.contains(r#"application.name = "VRChat.exe""#), "{r}");
            assert!(
                r.contains(&format!("target.object = \"{}\"", pw::MIC_SOURCE)),
                "{r}"
            );
            assert!(wayvr_soundboard_core::is_generated(&r));
        }
    }

    #[test]
    fn unit_uses_given_pipewire_and_relative_config() {
        // Regression: /usr/bin/pipewire and %h/.config were hard-coded (broken on NixOS and
        // with a custom XDG_CONFIG_HOME).
        let u = unit_file(Path::new("/run/current-system/sw/bin/pipewire"));
        assert!(
            u.contains("ExecStart=/run/current-system/sw/bin/pipewire -c wayvr-soundboard.conf")
        );
        assert!(!u.contains("@PIPEWIRE@") && !u.contains("%h/.config"));
        assert!(wayvr_soundboard_core::is_generated(&u));
    }
}
