//! Stands in for the `rfd` crate, which has no iOS backend: the same calls, and every dialog answers as if
//! cancelled. The game folder is fixed on iOS (the app's container), so nothing there needs a folder picked.

use std::path::{Path, PathBuf};

pub struct FileDialog;

impl FileDialog {
    pub fn new() -> Self {
        Self
    }

    pub fn set_title(self, _title: impl Into<String>) -> Self {
        self
    }

    pub fn set_directory(self, _dir: impl AsRef<Path>) -> Self {
        self
    }

    pub fn pick_folder(self) -> Option<PathBuf> {
        log::warn!("a folder dialog was asked for: iOS has none");
        None
    }
}
