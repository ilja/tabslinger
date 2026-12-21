//! The names song files get.

use std::path::{Path, PathBuf};

use super::EXTENSION;

/// Leaves room within the 255-byte file name limit for the recovery suffix, the extension and
/// the temporary name a write goes through.
const MAX_STEM_BYTES: usize = 180;

/// A song's name made safe to start a file name with.
pub(super) fn file_stem_for(name: &str) -> String {
    let safe = name.replace(['/', ':'], "-");
    safe[..safe.floor_char_boundary(MAX_STEM_BYTES)].to_owned()
}

/// `path`, ending in `.tabslinger`.
pub(super) fn with_extension(path: &Path) -> PathBuf {
    if path.to_string_lossy().ends_with(EXTENSION) {
        return path.to_path_buf();
    }
    let mut named = path.as_os_str().to_owned();
    named.push(EXTENSION);
    PathBuf::from(named)
}

pub(super) fn unused_recovery_path(dir: &Path, name: &str) -> PathBuf {
    let mut path = dir.join(format!("{name} (recovered){EXTENSION}"));
    let mut number = 1;
    while path.exists() {
        number += 1;
        path = dir.join(format!("{name} (recovered {number}){EXTENSION}"));
    }
    path
}
