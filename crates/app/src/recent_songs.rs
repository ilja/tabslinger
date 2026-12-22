//! The songs under File › Open Recent, kept in `prefs.json`.

use std::path::{Path, PathBuf};

use rune::prefs::{Prefs, PrefsError};

const RECENT_KEY: &str = "recent_files";
const RECENT_LIMIT: usize = 10;

#[derive(Debug, Default)]
pub struct RecentSongs(Vec<PathBuf>);

impl RecentSongs {
    pub fn load(prefs: &Prefs) -> Self {
        let stored = prefs.get::<Vec<String>>(RECENT_KEY).unwrap_or_default();
        Self(stored.into_iter().map(PathBuf::from).collect())
    }

    /// The songs whose file is still there, newest first.
    pub fn existing(&self) -> Vec<PathBuf> {
        self.0
            .iter()
            .filter(|path| path.is_file())
            .cloned()
            .collect()
    }

    /// The song that was opened or saved last, if its file is still there.
    pub fn newest(&self) -> Option<PathBuf> {
        self.0.first().filter(|path| path.is_file()).cloned()
    }

    pub fn remember(&mut self, path: &Path, prefs: &mut Prefs) {
        self.0.retain(|known| known != path && known.is_file());
        self.0.insert(0, path.to_path_buf());
        self.0.truncate(RECENT_LIMIT);
        self.save(prefs);
    }

    pub fn clear(&mut self, prefs: &mut Prefs) {
        self.0.clear();
        self.save(prefs);
    }

    /// A failed write keeps the list for this run.
    fn save(&self, prefs: &mut Prefs) {
        let stored: Vec<String> = self
            .0
            .iter()
            .filter_map(|path| path.to_str().map(str::to_owned))
            .collect();
        let _: Result<(), PrefsError> = prefs.set(RECENT_KEY, &stored);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    #[test]
    fn keeps_the_ten_newest_existing_songs_across_a_relaunch() {
        let dir = TestDir::new();
        let mut prefs = Prefs::memory();
        let mut recent = RecentSongs::default();
        let paths: Vec<PathBuf> = (0..12)
            .map(|index| dir.path().join(format!("{index}.tabslinger")))
            .collect();
        for path in &paths {
            std::fs::write(path, "").expect("write song");
            recent.remember(path, &mut prefs);
        }
        recent.remember(&paths[5], &mut prefs);
        std::fs::remove_file(&paths[11]).expect("remove song");

        let listed = RecentSongs::load(&prefs).existing();

        let expected = [5, 10, 9, 8, 7, 6, 4, 3, 2].map(|index: usize| paths[index].clone());
        assert_eq!(listed, expected);
    }
}
