//! Every file location the tool reads or writes, derived from the XDG directories once.

use std::path::PathBuf;

use anyhow::{Context, Result};

/// Name of the WayVR custom panel (`theme/gui/<PANEL>.xml`).
pub const PANEL: &str = "sounds";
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
    /// `~/.config/wireplumber/wireplumber.conf.d`
    pub wireplumber_dir: PathBuf,
}

impl Paths {
    pub fn from_env() -> Result<Self> {
        let cfg = dirs::config_dir().context("cannot determine the XDG config directory")?;
        Ok(Self {
            config_dir: cfg.join("wayvr-soundboard"),
            wayvr_dir: cfg.join("wayvr"),
            pipewire_conf: cfg.join("pipewire/wayvr-soundboard.conf"),
            unit_file: cfg.join("systemd/user").join(UNIT),
            wireplumber_dir: cfg.join("wireplumber/wireplumber.conf.d"),
        })
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    /// Current volume in percent, one number.
    pub fn volume_file(&self) -> PathBuf {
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

    pub fn panel_registration(&self) -> PathBuf {
        self.wayvr_dir.join("conf.d/wayvr-soundboard.yaml")
    }

    /// WirePlumber rule routing one application's mic input to the soundboard mic.
    pub fn route_rule(&self, app_slug: &str) -> PathBuf {
        self.wireplumber_dir
            .join(format!("60-wayvr-soundboard-{app_slug}.conf"))
    }
}

/// Writes `contents` atomically (temp file + rename), creating parent folders.
pub fn write_file(path: &std::path::Path, contents: &str) -> Result<()> {
    let dir = path
        .parent()
        .with_context(|| format!("{} has no parent folder", path.display()))?;
    std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    let tmp = path.with_extension("tmp-wayvr-soundboard");
    std::fs::write(&tmp, contents).with_context(|| format!("cannot write {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("cannot replace {}", path.display()))
}
