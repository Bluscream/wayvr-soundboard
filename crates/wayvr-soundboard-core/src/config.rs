//! User configuration (`~/.config/wayvr-soundboard/config.toml`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Error;

/// Settings read from `config.toml`. Every field has a default, so an empty file is valid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct Config {
    /// Folders scanned recursively for sounds.
    pub sound_dirs: Vec<PathBuf>,
    /// Top-level folder names whose subfolders become separate tabs
    /// (`Sounds/Teamspeak/x.mp3` -> tab "Teamspeak" instead of "Sounds").
    pub split_dirs: Vec<String>,
    /// Volume change per press of "Vol -" / "Vol +", in percent.
    pub volume_step: u16,
    /// Upper volume limit in percent; above 100 PipeWire amplifies and may clip.
    pub volume_max: u16,
    /// Longest button label before it is cut off with an ellipsis.
    pub label_max_chars: usize,
    /// Sound buttons per page; bigger tabs get Prev/Next buttons so the panel never grows
    /// Opt-in pagination: at most this many sound buttons per page, with Prev/Next buttons.
    /// Unset (the default) puts every sound of a tab on one page; VR has room to spare.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_size: Option<usize>,
    /// Hand-written WayVR panels to keep registered alongside the soundboard. WayVR reads a
    /// single `custom_panels` list, so the file this tool writes must list them too.
    pub extra_panels: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            sound_dirs: Vec::new(),
            split_dirs: vec!["Sounds".into()],
            volume_step: 10,
            volume_max: 150,
            label_max_chars: 28,
            page_size: None,
            extra_panels: Vec::new(),
        }
    }
}

impl Config {
    /// Reads the config file; a missing file yields the defaults.
    ///
    /// # Errors
    /// Returns an error when the file exists but cannot be read or parsed.
    pub fn load(path: &Path) -> Result<Self, Error> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|source| Error::ConfigParse {
                path: path.to_path_buf(),
                source,
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(Error::Io {
                path: path.to_path_buf(),
                source,
            }),
        }
    }

    /// Serializes the config as commented-free TOML.
    ///
    /// # Errors
    /// Returns an error if serialization fails (it cannot for this type, but the API is fallible).
    pub fn to_toml(&self) -> Result<String, Error> {
        toml::to_string_pretty(self).map_err(Error::ConfigSerialize)
    }
}

/// The two independent volumes: what goes into the virtual mic, and what you hear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channel {
    /// Into "VR Soundboard Mic", i.e. what others hear.
    Send,
    /// To your own headset or speakers.
    Listen,
}

impl Channel {
    pub const ALL: [Self; 2] = [Self::Send, Self::Listen];

    /// Lower-case name used on the command line and in file names.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Send => "send",
            Self::Listen => "listen",
        }
    }

    /// Name shown in the panel.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Send => "Send",
            Self::Listen => "Listen",
        }
    }

    /// Element id of this channel's label in the panel (updated live via `wayvrctl`).
    #[must_use]
    pub fn label_id(self) -> &'static str {
        match self {
            Self::Send => "vol_send_label",
            Self::Listen => "vol_listen_label",
        }
    }

    /// Parses `send` / `listen` (case-insensitive).
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|c| c.name().eq_ignore_ascii_case(s))
    }
}

/// Both volumes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Volumes {
    pub send: Volume,
    pub listen: Volume,
}

impl Default for Volumes {
    fn default() -> Self {
        Self {
            send: Volume::DEFAULT,
            listen: Volume::DEFAULT,
        }
    }
}

impl Volumes {
    #[must_use]
    pub fn get(self, ch: Channel) -> Volume {
        match ch {
            Channel::Send => self.send,
            Channel::Listen => self.listen,
        }
    }
}

/// Playback volume in percent (0 = silent, 100 = original level).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Volume(u16);

impl Volume {
    /// The level a fresh install starts at.
    pub const DEFAULT: Self = Self(100);

    /// Creates a volume, clamped to `0..=max`.
    #[must_use]
    pub fn new(percent: u16, max: u16) -> Self {
        Self(percent.min(max))
    }

    /// Parses the stored state file content; anything invalid falls back to the default.
    #[must_use]
    pub fn parse_state(text: &str, max: u16) -> Self {
        text.trim()
            .parse()
            .map_or(Self::DEFAULT, |p| Self::new(p, max))
    }

    #[must_use]
    pub fn percent(self) -> u16 {
        self.0
    }

    /// One step louder, not exceeding `max`.
    #[must_use]
    pub fn up(self, step: u16, max: u16) -> Self {
        Self::new(self.0.saturating_add(step), max)
    }

    /// One step quieter, not below zero.
    #[must_use]
    pub fn down(self, step: u16) -> Self {
        Self(self.0.saturating_sub(step))
    }

    /// Linear gain factor in the decimal form `pw-play --volume` and `wpctl` accept.
    #[must_use]
    pub fn factor(self) -> String {
        format!("{}.{:02}", self.0 / 100, self.0 % 100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_gives_defaults() -> Result<(), Error> {
        let dir = tempfile::tempdir().map_err(|source| Error::Io {
            path: "tmp".into(),
            source,
        })?;
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "").map_err(|source| Error::Io {
            path: path.clone(),
            source,
        })?;
        assert_eq!(Config::load(&path)?, Config::default());
        Ok(())
    }

    #[test]
    fn missing_file_gives_defaults() -> Result<(), Error> {
        assert_eq!(
            Config::load(Path::new("/nonexistent/wayvr-sb.toml"))?,
            Config::default()
        );
        Ok(())
    }

    #[test]
    fn unknown_key_is_rejected() {
        let parsed: Result<Config, _> = toml::from_str("sound_dir = \"/x\"");
        assert!(
            parsed.is_err(),
            "a typo in a key must not be silently ignored"
        );
    }

    #[test]
    fn round_trips_through_toml() -> Result<(), Error> {
        let cfg = Config {
            sound_dirs: vec!["/a b/ü".into()],
            ..Config::default()
        };
        let back: Config =
            toml::from_str(&cfg.to_toml()?).map_err(|source| Error::ConfigParse {
                path: "inline".into(),
                source,
            })?;
        assert_eq!(back, cfg);
        Ok(())
    }

    #[test]
    fn volume_clamps_and_steps() {
        let v = Volume::new(200, 150);
        assert_eq!(v.percent(), 150);
        assert_eq!(v.up(10, 150).percent(), 150);
        assert_eq!(Volume::new(5, 150).down(10).percent(), 0);
        assert_eq!(Volume::new(90, 150).up(10, 150).percent(), 100);
    }

    #[test]
    fn volume_factor_format() {
        assert_eq!(Volume::new(100, 150).factor(), "1.00");
        assert_eq!(Volume::new(5, 150).factor(), "0.05");
        assert_eq!(Volume::new(150, 150).factor(), "1.50");
        assert_eq!(Volume::new(0, 150).factor(), "0.00");
    }

    #[test]
    fn channels() {
        assert_eq!(Channel::parse("SEND"), Some(Channel::Send));
        assert_eq!(Channel::parse("listen"), Some(Channel::Listen));
        assert_eq!(Channel::parse("both"), None);
        assert_ne!(Channel::Send.label_id(), Channel::Listen.label_id());
        let v = Volumes {
            send: Volume::new(30, 150),
            listen: Volume::new(90, 150),
        };
        assert_eq!(v.get(Channel::Send).percent(), 30);
        assert_eq!(v.get(Channel::Listen).percent(), 90);
    }

    #[test]
    fn volume_state_parsing() {
        assert_eq!(Volume::parse_state("80\n", 150).percent(), 80);
        assert_eq!(Volume::parse_state("garbage", 150), Volume::DEFAULT);
        assert_eq!(Volume::parse_state("999", 150).percent(), 150);
    }
}
