//! Scanning sound folders into tabs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::Error;

/// File extensions `pw-play` decodes (through libsndfile). Verified against PipeWire 1.6:
/// m4a/aac/mp4/webm/mka are rejected with "Format not recognised", so they are not listed.
pub const EXTENSIONS: &[&str] = &["mp3", "wav", "ogg", "oga", "flac", "opus"];

/// Tab for files lying directly in a scanned root folder.
pub const OTHER_TAB: &str = "Other";

/// Deeper nesting than this is almost certainly a symlink loop or a mistake.
const MAX_DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sound {
    pub path: PathBuf,
    /// File name without extension, as shown on the button (before [`label`] shortening).
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    pub name: String,
    pub sounds: Vec<Sound>,
}

/// All tabs, in display order. Sound ids are 1-based positions in [`Library::sounds`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Library {
    pub tabs: Vec<Tab>,
}

impl Library {
    /// Every sound in id order (tab by tab).
    pub fn sounds(&self) -> impl Iterator<Item = &Sound> {
        self.tabs.iter().flat_map(|t| t.sounds.iter())
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.tabs.iter().map(|t| t.sounds.len()).sum()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Whether `path` has an audio file extension `pw-play` can decode (case-insensitive).
#[must_use]
pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// The path's components as strings, or `None` when any of them is not valid UTF-8 or
/// contains a control character.
fn clean_components(rel: &Path) -> Option<Vec<String>> {
    rel.components()
        .map(|c| {
            c.as_os_str()
                .to_str()
                .filter(|s| !s.chars().any(char::is_control))
                .map(str::to_owned)
        })
        .collect()
}

/// The tab a file belongs to, from its path components relative to the scanned root.
fn tab_name(rel: &[String], split_dirs: &[String]) -> String {
    match rel {
        [] | [_] => OTHER_TAB.into(),
        [top, sub, _, ..] if split_dirs.contains(top) => sub.clone(),
        [top, ..] => top.clone(),
    }
}

/// Recursively scans `roots` and groups the audio files into tabs.
///
/// # Errors
/// Returns an error when a root folder does not exist or is not a directory.
pub fn scan(roots: &[PathBuf], split_dirs: &[String]) -> Result<Library, Error> {
    let mut tabs: BTreeMap<String, Vec<Sound>> = BTreeMap::new();
    for root in roots {
        if !root.is_dir() {
            return Err(Error::NotADirectory(root.clone()));
        }
        let walker = WalkDir::new(root)
            .follow_links(true)
            .max_depth(MAX_DEPTH)
            .sort_by_file_name();
        // Unreadable entries (permissions, dangling links) are skipped, not fatal: one bad
        // file must not take the whole soundboard down.
        for entry in walker.into_iter().filter_map(Result::ok) {
            let path = entry.path();
            if !entry.file_type().is_file() || !is_audio(path) {
                continue;
            }
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            // The sound list is one path per line and names end up in the panel XML, so
            // paths that are not UTF-8 or contain control characters (newlines!) are skipped.
            let Some(parts) = clean_components(rel) else {
                continue;
            };
            let title = path
                .file_stem()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            tabs.entry(tab_name(&parts, split_dirs))
                .or_default()
                .push(Sound {
                    path: path.to_path_buf(),
                    title,
                });
        }
    }
    let mut tabs: Vec<Tab> = tabs
        .into_iter()
        .map(|(name, mut sounds)| {
            sounds.sort_by_cached_key(|s| s.title.to_lowercase());
            Tab { name, sounds }
        })
        .collect();
    tabs.sort_by_cached_key(|t| {
        (
            t.name == OTHER_TAB,
            t.name.trim_start_matches('_').to_lowercase(),
        )
    });
    Ok(Library { tabs })
}

/// Button text for a title: emoji removed (WayVR's font has none, they render as gaps),
/// a dangling " -" separator dropped, and cut to `max_chars` with an ellipsis.
#[must_use]
pub fn label(title: &str, max_chars: usize) -> String {
    let kept: String = title
        .chars()
        .filter(|&c| renders_in_panel_font(c))
        .collect();
    let trimmed = kept
        .trim()
        .trim_end_matches(['-', '–', '—', '_', ' '])
        .trim();
    if trimmed.is_empty() {
        return "?".into();
    }
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_owned();
    }
    let cut: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

/// Emoji and pictographs render as empty boxes in WayVR's panel font; everything else
/// (Latin, Cyrillic, CJK, …) is kept. Control characters never reach a label.
fn renders_in_panel_font(c: char) -> bool {
    let cp = u32::from(c);
    let emoji = (0x1F000..=0x1FAFF).contains(&cp) // pictographs, emoticons, transport, …
        || (0x2600..=0x27BF).contains(&cp)        // misc symbols, dingbats
        || (0x2B00..=0x2BFF).contains(&cp)        // arrows/stars used as emoji
        || (0xFE00..=0xFE0F).contains(&cp)        // variation selectors
        || cp == 0x200D; // zero-width joiner
    !emoji && !c.is_control()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(p: &str) -> Vec<String> {
        p.split('/').map(String::from).collect()
    }

    #[test]
    fn tab_rules() {
        let split = vec!["Sounds".to_string()];
        assert_eq!(tab_name(&parts("a.mp3"), &split), OTHER_TAB);
        assert_eq!(tab_name(&parts("Music/a.mp3"), &split), "Music");
        assert_eq!(tab_name(&parts("Music/deep/a.mp3"), &split), "Music");
        assert_eq!(
            tab_name(&parts("Sounds/Teamspeak/a.mp3"), &split),
            "Teamspeak"
        );
        assert_eq!(
            tab_name(&parts("Sounds/Teamspeak/x/a.mp3"), &split),
            "Teamspeak"
        );
        // A file directly inside a split folder keeps the folder's own name.
        assert_eq!(tab_name(&parts("Sounds/a.mp3"), &split), "Sounds");
    }

    #[test]
    fn labels() {
        assert_eq!(label("TS3 Chat Message - 💬", 28), "TS3 Chat Message");
        assert_eq!(label("Wer wird Millionär", 28), "Wer wird Millionär");
        assert_eq!(label("💬", 28), "?");
        assert_eq!(label("abcdefghij", 5), "abcd…");
        assert_eq!(label("Price 5€", 28), "Price 5€");
        assert_eq!(
            label("ドラム ロール", 28),
            "ドラム ロール",
            "CJK must survive"
        );
        assert_eq!(label("ok 👍🏽 ⭐", 28), "ok");
        assert_eq!(label("tab\there", 28), "tabhere");
    }

    #[test]
    fn audio_extensions() {
        assert!(is_audio(Path::new("a.MP3")));
        assert!(is_audio(Path::new("dir/b.opus")));
        assert!(!is_audio(Path::new("Soundboard.xml")));
        assert!(!is_audio(Path::new("noext")));
        // Regression: pw-play cannot decode these, so they must not get dead buttons.
        for bad in ["a.m4a", "a.aac", "a.webm", "a.mp4", "a.mka"] {
            assert!(!is_audio(Path::new(bad)), "{bad}");
        }
    }

    #[test]
    fn scan_groups_and_orders() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        for f in [
            "Sounds/Teamspeak/b.mp3",
            "Sounds/Teamspeak/a.wav",
            "Sounds/_UNSORTED/x.ogg",
            "Music/song.flac",
            "loose.mp3",
            "Music/cover.jpg",
        ] {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().ok_or("no parent")?)?;
            std::fs::write(&p, b"")?;
        }
        let lib = scan(&[root.to_path_buf()], &["Sounds".to_string()])?;
        let names: Vec<&str> = lib.tabs.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Music", "Teamspeak", "_UNSORTED", OTHER_TAB]);
        let ts: Vec<&str> = lib.tabs[1]
            .sounds
            .iter()
            .map(|s| s.title.as_str())
            .collect();
        assert_eq!(ts, ["a", "b"]);
        assert_eq!(lib.len(), 5, "the .jpg must not be picked up");
        Ok(())
    }

    #[test]
    fn skips_names_with_control_characters() -> Result<(), Box<dyn std::error::Error>> {
        // Regression: a newline in a file name shifted every later id in sounds.list.
        let dir = tempfile::tempdir()?;
        std::fs::write(dir.path().join("ok.mp3"), b"")?;
        std::fs::write(dir.path().join("bad\nname.mp3"), b"")?;
        std::fs::create_dir(dir.path().join("tab\x07"))?;
        std::fs::write(dir.path().join("tab\x07/inner.mp3"), b"")?;
        let lib = scan(&[dir.path().to_path_buf()], &[])?;
        let titles: Vec<&str> = lib.sounds().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["ok"]);
        Ok(())
    }

    #[test]
    fn sorts_sounds_case_insensitively() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        for f in ["b.mp3", "A.mp3", "c.mp3"] {
            std::fs::write(dir.path().join(f), b"")?;
        }
        let lib = scan(&[dir.path().to_path_buf()], &[])?;
        let titles: Vec<&str> = lib.sounds().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["A", "b", "c"]);
        Ok(())
    }

    #[test]
    fn missing_root_is_an_error() {
        assert!(matches!(
            scan(&["/nonexistent/sb".into()], &[]),
            Err(Error::NotADirectory(_))
        ));
    }
}
