//! The only filesystem code: path checks and atomic document writes.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Absolute and ending in ".tabslinger" (case-sensitive), else Err(message).
pub fn check_path(path: &str) -> Result<PathBuf, String> {
    let candidate = Path::new(path);
    if candidate.is_absolute() && path.ends_with(".tabslinger") {
        Ok(candidate.to_path_buf())
    } else {
        Err(format!(
            "{path} is not an absolute path ending in .tabslinger."
        ))
    }
}

pub fn read(path: &Path) -> io::Result<String> {
    fs::read_to_string(path)
}

pub fn exists(path: &Path) -> bool {
    path.exists()
}

/// Write `<dir>/.<name>.tmp-<pid>`, sync_all, rename over `path`. The temp file is removed on error.
pub fn write_atomic(path: &Path, contents: &str) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "path has no directory"))?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "path has no file name"))?;
    let mut temp_name = OsString::from(".");
    temp_name.push(name);
    temp_name.push(format!(".tmp-{}", std::process::id()));
    let temp = dir.join(temp_name);

    let result = (|| {
        let mut file = File::create(&temp)?;
        file.write_all(contents.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir() -> PathBuf {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("tsm-files-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn check_path_requires_absolute_and_suffix() {
        assert!(check_path("/tmp/a.tabslinger").is_ok());
        assert!(check_path("a.tabslinger").is_err());
        assert!(check_path("/tmp/a.txt").is_err());
        assert!(check_path("/tmp/a.TABSLINGER").is_err());
    }

    #[test]
    fn write_atomic_leaves_no_temp_file_and_replaces_existing() {
        let dir = temp_dir();
        let path = dir.join("song.tabslinger");
        write_atomic(&path, "first").unwrap();
        assert_eq!(read(&path).unwrap(), "first");
        write_atomic(&path, "second").unwrap();
        assert_eq!(read(&path).unwrap(), "second");
        let names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["song.tabslinger".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }
}
