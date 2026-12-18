//! Every file location the tool reads or writes, derived from the XDG directories once.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::{Context, Result, bail};
use log::info;
use wayvr_soundboard_core::{Channel, is_generated};

/// Name of the WayVR custom panel (`theme/gui/<PANEL>.xml`). Deliberately specific: a generic
/// name like `sounds` could collide with a panel the user wrote themselves.
pub const PANEL: &str = "wayvr-soundboard";
/// systemd user unit that hosts the virtual mic.
pub const UNIT: &str = "wayvr-soundboard-mic.service";

#[derive(Debug, Clone)]
pub struct Paths {
    /// `~/.config/wayvr-soundboard`
    pub config_dir: PathBuf,
    /// `~/.config/wayvr`
    pub wayvr_dir: PathBuf,
    /// `~/.config/pipewire/wayvr-soundboard.conf`
    pub pipewire_conf: PathBuf,
    /// `~/.config/systemd/user/<UNIT>`
    pub unit_file: PathBuf,
    /// `~/.config/pipewire`
    pub pipewire_dir: PathBuf,
}

impl Paths {
    pub fn from_env() -> Result<Self> {
        let cfg = dirs::config_dir().context("cannot determine the XDG config directory")?;
        Ok(Self {
            config_dir: cfg.join("wayvr-soundboard"),
            wayvr_dir: cfg.join("wayvr"),
            pipewire_conf: cfg.join("pipewire/wayvr-soundboard.conf"),
            unit_file: cfg.join("systemd/user").join(UNIT),
            pipewire_dir: cfg.join("pipewire"),
        })
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    /// One channel's volume in percent, one number (`volume-send`, `volume-listen`).
    pub fn volume_file(&self, ch: Channel) -> PathBuf {
        self.config_dir.join(format!("volume-{}", ch.name()))
    }

    /// The single shared volume of older versions; the starting value for both channels.
    pub fn legacy_volume_file(&self) -> PathBuf {
        self.config_dir.join("volume")
    }

    /// Line N = absolute path of sound id N; written by `scan`, read by `play N`.
    pub fn sound_list(&self) -> PathBuf {
        self.config_dir.join("sounds.list")
    }

    pub fn panel_xml(&self) -> PathBuf {
        self.wayvr_dir
            .join("theme/gui")
            .join(format!("{PANEL}.xml"))
    }

    /// The settings panel (gear button) next to the main panel.
    pub fn settings_xml(&self) -> PathBuf {
        self.wayvr_dir
            .join("theme/gui")
            .join(format!("{PANEL}-settings.xml"))
    }

    /// The title-bar icons, rewritten on every scan.
    pub fn icon_dir(&self) -> PathBuf {
        self.config_dir.join("icons")
    }

    pub fn panel_registration(&self) -> PathBuf {
        self.wayvr_dir.join("conf.d/wayvr-soundboard.yaml")
    }

    /// Folders holding the per-app route rules: `pipewire-pulse.conf.d` (apps using the
    /// PulseAudio API: Proton games, Discord, browsers) and `client.conf.d` (native PipeWire
    /// apps). Both are read when the app's stream is created.
    pub fn route_dirs(&self) -> [PathBuf; 2] {
        [
            self.pipewire_dir.join("pipewire-pulse.conf.d"),
            self.pipewire_dir.join("client.conf.d"),
        ]
    }

    /// File name of the route rule for one application.
    pub fn route_file_name(app_slug: &str) -> String {
        format!("60-wayvr-soundboard-{app_slug}.conf")
    }
}

/// Writes `contents` atomically (temp file + rename), creating parent folders. Returns
/// whether the file content actually changed.
pub fn write_file(path: &Path, contents: &str) -> Result<bool> {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    if std::fs::read_to_string(path).is_ok_and(|old| old == contents) {
        return Ok(false);
    }
    let dir = path
        .parent()
        .with_context(|| format!("{} has no parent folder", path.display()))?;
    std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    // Unique per process and call: two quick button presses run two processes at once.
    let tmp = dir.join(format!(
        ".{}.{}-{}.tmp",
        path.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&tmp, contents).with_context(|| format!("cannot write {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("cannot replace {}", path.display()))?;
    Ok(true)
}

/// Like [`write_file`], but refuses to replace a file this tool did not generate.
pub fn write_owned(path: &Path, contents: &str) -> Result<bool> {
    // Bytes, not text: a non-UTF-8 file must count as foreign, not slip past the check.
    if let Ok(old) = std::fs::read(path)
        && !is_generated(&String::from_utf8_lossy(&old))
    {
        bail!(
            "{} exists and was not created by wayvr-soundboard; move it away first",
            path.display()
        );
    }
    write_file(path, contents)
}

/// Deletes `path` if it exists and was generated by this tool; leaves anything else alone.
pub fn remove_owned(path: &Path) -> Result<()> {
    match std::fs::read(path) {
        Ok(raw) if is_generated(&String::from_utf8_lossy(&raw)) => {
            std::fs::remove_file(path)
                .with_context(|| format!("cannot remove {}", path.display()))?;
            info!("removed {}", path.display());
        }
        Ok(_) => info!("kept {} (not created by wayvr-soundboard)", path.display()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e).with_context(|| format!("cannot read {}", path.display())),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ownership_is_respected() -> Result<()> {
        // Regression: install/scan overwrote and uninstall deleted a user's own panel file.
        let dir = tempfile::tempdir()?;
        let mine = dir.path().join("mine.xml");
        std::fs::write(&mine, "<layout>hand-written</layout>")?;
        assert!(write_owned(&mine, "x").is_err());
        remove_owned(&mine)?;
        assert!(mine.exists(), "a foreign file must never be deleted");

        let ours = dir.path().join("ours.xml");
        assert!(write_owned(
            &ours,
            "<!-- GENERATED by wayvr-soundboard -->"
        )?);
        assert!(
            !write_owned(&ours, "<!-- GENERATED by wayvr-soundboard -->")?,
            "unchanged"
        );
        remove_owned(&ours)?;
        assert!(!ours.exists());
        Ok(())
    }
}
