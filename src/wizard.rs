//! The interactive part of `install`: asks for everything that was not given as an option.
//! Every question can be skipped with its command-line option, and `--yes` (or a
//! non-interactive stdin) answers all remaining ones with their defaults.

use std::collections::BTreeSet;
use std::io::IsTerminal as _;
use std::path::PathBuf;

use anyhow::{Context, Result};
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Confirm, Input, MultiSelect};
use log::info;
use wayvr_soundboard_core::Config;

use crate::paths::{PANEL, Paths};
use crate::pw;

/// WayVR's own built-in panels (`theme/gui/*.xml` overrides of them are not custom panels).
const BUILTIN_PANELS: &[&str] = &[
    "alttab-help",
    "anchor",
    "decor",
    "edit",
    "grab-help",
    "keyboard",
    "screencast",
    "toast",
    "watch",
    "whisper",
];

/// `install` options; anything left empty/unset is asked for.
// Each bool is an independent command-line switch (`--no-paging`, `--yes`, …); an enum or
// state machine would only re-encode the same flags.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Default)]
pub struct Flags {
    pub sound_dirs: Vec<PathBuf>,
    pub extra_panels: Vec<String>,
    pub no_extra_panels: bool,
    pub page_size: Option<usize>,
    pub no_paging: bool,
    pub routes: Vec<String>,
    pub no_route: bool,
    pub yes: bool,
}

/// What to do with `page_size` in the config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paging {
    /// Not asked and not given: keep whatever the config says.
    Unchanged,
    Off,
    PerPage(usize),
}

impl Paging {
    /// Writes the choice into `cfg`; returns whether anything changed.
    pub fn apply(self, cfg: &mut Config) -> bool {
        let new = match self {
            Self::Unchanged => return false,
            Self::Off => None,
            Self::PerPage(n) => Some(n),
        };
        let changed = cfg.page_size != new;
        cfg.page_size = new;
        changed
    }
}

/// The decisions the install runs with.
#[derive(Debug)]
pub struct Answers {
    pub sound_dirs: Vec<PathBuf>,
    pub extra_panels: Vec<String>,
    pub paging: Paging,
    pub routes: Vec<String>,
}

pub fn resolve(paths: &Paths, flags: &Flags) -> Result<Answers> {
    let interactive = !flags.yes && std::io::stdin().is_terminal();
    let cfg = Config::load(&paths.config_file())?;
    let theme = ColorfulTheme::default();
    if interactive {
        println!(
            "wayvr-soundboard setup. Every question can also be answered with an option; see --help.\n"
        );
    }
    Ok(Answers {
        sound_dirs: sound_dirs(flags, &cfg, interactive, &theme)?,
        extra_panels: extra_panels(paths, flags, &cfg, interactive, &theme)?,
        paging: paging(flags, interactive, &theme)?,
        routes: routes(flags, interactive, &theme)?,
    })
}

fn default_sound_dir() -> PathBuf {
    dirs::audio_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Music")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Soundboard")
}

fn sound_dirs(
    flags: &Flags,
    cfg: &Config,
    interactive: bool,
    theme: &ColorfulTheme,
) -> Result<Vec<PathBuf>> {
    let dirs = if !flags.sound_dirs.is_empty() {
        flags.sound_dirs.clone()
    } else if !cfg.sound_dirs.is_empty() {
        // Already configured (re-run / upgrade): nothing to ask.
        return Ok(Vec::new());
    } else if interactive {
        let answer: String = Input::with_theme(theme)
            .with_prompt("Folder with your sounds (subfolders become tabs)")
            .default(default_sound_dir().to_string_lossy().into_owned())
            .interact_text()?;
        vec![expand_home(&answer)]
    } else {
        vec![default_sound_dir()]
    };
    for d in &dirs {
        if !d.exists() {
            std::fs::create_dir_all(d).with_context(|| format!("cannot create {}", d.display()))?;
            info!("created {} (put your sound files there)", d.display());
        }
    }
    Ok(dirs)
}

fn expand_home(s: &str) -> PathBuf {
    match (s.strip_prefix("~/"), dirs::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(s),
    }
}

/// Custom panels the user already has: XML files in `theme/gui` that are neither WayVR's
/// built-ins nor ours, plus anything another `conf.d` file registers.
fn existing_custom_panels(paths: &Paths) -> BTreeSet<String> {
    let ours = [PANEL.to_owned(), format!("{PANEL}-settings")];
    let mut found = BTreeSet::new();
    if let Ok(entries) = std::fs::read_dir(paths.wayvr_dir.join("theme/gui")) {
        for p in entries.filter_map(Result::ok).map(|e| e.path()) {
            if p.extension().is_some_and(|e| e == "xml")
                && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
                && !BUILTIN_PANELS.contains(&stem)
                && !ours.iter().any(|o| o == stem)
            {
                found.insert(stem.to_owned());
            }
        }
    }
    found
}

fn extra_panels(
    paths: &Paths,
    flags: &Flags,
    cfg: &Config,
    interactive: bool,
    theme: &ColorfulTheme,
) -> Result<Vec<String>> {
    if !flags.extra_panels.is_empty() || flags.no_extra_panels {
        return Ok(flags.extra_panels.clone());
    }
    let new: Vec<String> = existing_custom_panels(paths)
        .into_iter()
        .filter(|p| !cfg.extra_panels.contains(p))
        .collect();
    if new.is_empty() {
        return Ok(Vec::new());
    }
    if !interactive {
        // Keeping them registered is the safe default: WayVR has only one panel list.
        return Ok(new);
    }
    let picked = MultiSelect::with_theme(theme)
        .with_prompt("Keep these WayVR panels of yours registered? (space toggles, enter confirms)")
        .items(&new)
        .defaults(&vec![true; new.len()])
        .interact()?;
    Ok(picked.into_iter().map(|i| new[i].clone()).collect())
}

fn paging(flags: &Flags, interactive: bool, theme: &ColorfulTheme) -> Result<Paging> {
    if flags.no_paging {
        return Ok(Paging::Off);
    }
    if let Some(n) = flags.page_size {
        return Ok(Paging::PerPage(n.max(1)));
    }
    if !interactive {
        return Ok(Paging::Unchanged);
    }
    let paged = Confirm::with_theme(theme)
        .with_prompt("Split big tabs into pages? (VR has room, so the default is no)")
        .default(false)
        .interact()?;
    if !paged {
        return Ok(Paging::Off);
    }
    let n: usize = Input::with_theme(theme)
        .with_prompt("Sound buttons per page")
        .default(30)
        .interact_text()?;
    Ok(Paging::PerPage(n.max(1)))
}

fn routes(flags: &Flags, interactive: bool, theme: &ColorfulTheme) -> Result<Vec<String>> {
    if !flags.routes.is_empty() || flags.no_route || !interactive {
        return Ok(flags.routes.clone());
    }
    let apps = pw::recording_apps().unwrap_or_default();
    if apps.is_empty() {
        println!(
            "No app is recording right now; route one later with `wayvr-soundboard route <App>`."
        );
        return Ok(Vec::new());
    }
    let defaults: Vec<bool> = apps
        .iter()
        .map(|a| a.eq_ignore_ascii_case("VRChat.exe"))
        .collect();
    let picked = MultiSelect::with_theme(theme)
        .with_prompt("Which apps should hear the soundboard through their mic?")
        .items(&apps)
        .defaults(&defaults)
        .interact()?;
    Ok(picked.into_iter().map(|i| apps[i].clone()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_expansion() {
        if let Some(home) = dirs::home_dir() {
            assert_eq!(expand_home("~/Music/x"), home.join("Music/x"));
        }
        assert_eq!(expand_home("/abs/path"), PathBuf::from("/abs/path"));
    }

    #[test]
    fn non_interactive_uses_flags_and_safe_defaults() -> Result<()> {
        let flags = Flags {
            no_paging: true,
            routes: vec!["Discord".into()],
            yes: true,
            ..Flags::default()
        };
        assert_eq!(
            paging(&flags, false, &ColorfulTheme::default())?,
            Paging::Off
        );
        assert_eq!(
            routes(&flags, false, &ColorfulTheme::default())?,
            ["Discord"]
        );
        let flags = Flags {
            page_size: Some(0),
            ..Flags::default()
        };
        assert_eq!(
            paging(&flags, false, &ColorfulTheme::default())?,
            Paging::PerPage(1)
        );
        assert_eq!(
            paging(&Flags::default(), false, &ColorfulTheme::default())?,
            Paging::Unchanged,
            "unasked: config unchanged"
        );
        Ok(())
    }

    #[test]
    fn paging_apply() {
        let mut cfg = Config::default();
        assert!(!Paging::Unchanged.apply(&mut cfg));
        assert!(Paging::PerPage(30).apply(&mut cfg));
        assert_eq!(cfg.page_size, Some(30));
        assert!(
            !Paging::PerPage(30).apply(&mut cfg),
            "no change, no rewrite"
        );
        assert!(Paging::Off.apply(&mut cfg));
        assert_eq!(cfg.page_size, None);
    }

    #[test]
    fn finds_users_own_panels_only() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let gui = dir.path().join("wayvr/theme/gui");
        std::fs::create_dir_all(&gui)?;
        for f in [
            "watch.xml",
            "actions.xml",
            "quick-chat.xml",
            "wayvr-soundboard.xml",
            "wayvr-soundboard-settings.xml",
            "notes.txt",
        ] {
            std::fs::write(gui.join(f), "")?;
        }
        let paths = Paths {
            config_dir: dir.path().join("wsb"),
            wayvr_dir: dir.path().join("wayvr"),
            pipewire_conf: dir.path().join("pw.conf"),
            unit_file: dir.path().join("u.service"),
            pipewire_dir: dir.path().join("pipewire"),
        };
        let found: Vec<String> = existing_custom_panels(&paths).into_iter().collect();
        assert_eq!(found, ["actions", "quick-chat"]);
        Ok(())
    }
}
