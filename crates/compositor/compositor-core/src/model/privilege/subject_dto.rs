//! A subject as the stored files write it: `{ program = "/usr/bin/grim" }`,
//! `{ app = "org.gnome.Loupe", sandbox = "flatpak" }`, `{ responsible_app = "com.mitchellh.ghostty" }`
//! or `{ login = true }`.

use super::subject::{DesktopAppId, Engine, ProgramPath, Responsible, SandboxAppId, Subject};
use serde::{Deserialize, Serialize};

/// One subject, in any of its forms.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct SubjectDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    program: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sandbox: Option<Engine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    responsible_app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    login: Option<bool>,
}

impl SubjectDto {
    /// How `subject` is written.
    pub(super) fn of(subject: &Subject) -> SubjectDto {
        match subject {
            Subject::Program(path) => SubjectDto {
                program: Some(path.as_str().to_owned()),
                ..SubjectDto::default()
            },
            Subject::Sandboxed { app, engine } => SubjectDto {
                app: Some(app.as_str().to_owned()),
                sandbox: Some(*engine),
                ..SubjectDto::default()
            },
            Subject::Responsible(Responsible::App(app)) => SubjectDto {
                responsible_app: Some(app.as_str().to_owned()),
                ..SubjectDto::default()
            },
            Subject::Responsible(Responsible::Login) => SubjectDto {
                login: Some(true),
                ..SubjectDto::default()
            },
        }
    }

    /// The subject written, or nothing when the row names none of the forms well.
    pub(super) fn subject(&self) -> Option<Subject> {
        match (
            &self.program,
            &self.app,
            self.sandbox,
            &self.responsible_app,
            self.login,
        ) {
            (Some(program), None, None, None, None) => {
                ProgramPath::parse(program).ok().map(Subject::Program)
            }
            (None, Some(app), Some(engine), None, None) => SandboxAppId::parse(app)
                .ok()
                .map(|app| Subject::Sandboxed { app, engine }),
            (None, None, None, Some(app), None) => DesktopAppId::parse(app)
                .ok()
                .map(|app| Subject::Responsible(Responsible::App(app))),
            (None, None, None, None, Some(true)) => Some(Subject::Responsible(Responsible::Login)),
            _ => None,
        }
    }
}
