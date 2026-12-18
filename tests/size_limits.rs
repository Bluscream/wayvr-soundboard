//! Enforces the 1000-line file limit across every crate (Clippy has no file-length lint).

use std::path::{Path, PathBuf};

const LIMIT: usize = 1000;

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path
                .file_name()
                .is_some_and(|n| n == "target" || n == ".git")
            {
                continue;
            }
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_source_file_exceeds_limit() -> Result<(), std::io::Error> {
    let mut files = Vec::new();
    rust_files(Path::new(env!("CARGO_MANIFEST_DIR")), &mut files);
    assert!(
        files.len() > 3,
        "the walk found too few files; it is probably looking in the wrong place"
    );
    let mut over = Vec::new();
    for path in files {
        let lines = std::fs::read_to_string(&path)?.lines().count();
        if lines > LIMIT {
            over.push(format!(
                "{} - {lines} lines (limit {LIMIT})",
                path.display()
            ));
        }
    }
    assert!(
        over.is_empty(),
        "files over the size limit:\n{}",
        over.join("\n")
    );
    Ok(())
}
