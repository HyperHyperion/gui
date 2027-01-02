// SPDX-License-Identifier: AGPL-3.0-only
//! The list of the configuration files that the user opened before.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The largest number of files in the list.
const LIMIT: usize = 8;

/// The list. It is a text file with one path in each line.
pub struct Recent {
    /// The text file, if this computer has a directory for the settings of programs.
    file: Option<PathBuf>,
    paths: Vec<String>,
}

impl Recent {
    /// Reads the list.
    ///
    /// - `file`: the text file.
    pub fn read(file: Option<PathBuf>) -> Self {
        let text = file.as_ref().and_then(|file| fs::read_to_string(file).ok()).unwrap_or_default();
        Self { file, paths: text.lines().map(str::to_owned).collect() }
    }

    /// Returns the configuration files that are still there. The newest one is first.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.paths.iter().map(String::as_str).filter(|path| Path::new(path).is_file())
    }

    /// Puts a configuration file at the start of the list, and writes the list.
    ///
    /// - `path`: the absolute path of the file.
    pub fn add(&mut self, path: &str) -> io::Result<()> {
        self.paths.retain(|old| old != path);
        self.paths.insert(0, path.to_owned());
        self.paths.truncate(LIMIT);
        let Some(file) = &self.file else { return Ok(()) };
        if let Some(directory) = file.parent() {
            fs::create_dir_all(directory)?;
        }
        fs::write(file, self.paths.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_file_is_first_and_lost_files_go_away() {
        let directory = std::env::temp_dir().join(format!("gui-recent-{}", std::process::id()));
        let file = directory.join("settings/machines.txt");
        let machine =
            |number: usize| directory.join(format!("{number}.toml")).display().to_string();
        let mut recent = Recent::read(Some(file.clone()));
        fs::create_dir_all(&directory).unwrap();
        for number in 0..10 {
            fs::write(machine(number), "").unwrap();
            recent.add(&machine(number)).unwrap();
        }
        recent.add(&machine(5)).unwrap();
        fs::remove_file(machine(9)).unwrap();

        let recent = Recent::read(Some(file));
        let expected: Vec<String> = [5, 8, 7, 6, 4, 3, 2].map(machine).into();
        assert_eq!(recent.paths().collect::<Vec<_>>(), expected);
        fs::remove_dir_all(directory).unwrap();
    }
}
