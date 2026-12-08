//! The files the window reads and writes, and the work on them that blocks: the settings files,
//! the person's keymap and style sheets, and the installed apps' desktop entries. The types are `settings-app-files`', named here so the window reaches the files only
//! through this door; the commands that block run on a blocking thread, so the window keeps
//! drawing.

use crate::client::Client;
use settings_app_files::{StyleSheet, published_classes};
use settings_app_model::{OriginRule, ProgramBook};
use std::path::PathBuf;

pub use settings_app_files::{
    ConfigHome, DataHome, ExtensionHome, FileValues, FilesError, KeymapFiles, load, save,
};

/// What the person's style files hold, with the classes the installed apps publish.
#[derive(Debug, Clone, Default)]
pub struct StyleInputs {
    /// Each style file, with its owner.
    pub sheets: Vec<StyleSheet>,
    /// The classes each installed app publishes, which a style may use without a note.
    pub apps: Vec<Vec<String>>,
}

impl Client {
    /// The installed apps' desktop entries in `dirs`, judged by `rule`; empty when they could not
    /// be read.
    pub async fn scan_programs(&self, dirs: Vec<PathBuf>, rule: OriginRule) -> ProgramBook {
        tokio::task::spawn_blocking(move || settings_app_files::scan_programs(&dirs, &rule))
            .await
            .unwrap_or_default()
    }

    /// The person's style files and the classes the installed apps publish, read off the window's
    /// thread.
    pub async fn read_styles(
        &self,
        home: ConfigHome,
        data: DataHome,
        system: Vec<PathBuf>,
    ) -> StyleInputs {
        tokio::task::spawn_blocking(move || StyleInputs {
            sheets: settings_app_files::read_style_sheets(&home),
            apps: published_classes(&data, &system),
        })
        .await
        .unwrap_or_default()
    }
}
