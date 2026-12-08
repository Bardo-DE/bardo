//! `bardo_shell_v1` version 8: the table of key mapping profiles.
//!
//! The shell sends one row per app between `key_profiles_begin` and `key_profiles_end`; a
//! Wayland message is at most 4096 bytes, so a table of every installed app cannot go in one.
//! The rows wait in the part until the end puts them together; the model keeps the table
//! (`ShellRequest::KeyProfiles`) and decides which profile the keyboard target wants.

use super::shell::BardoShellPart;
use compositor_core::Event;
use compositor_core::input::remap::KeyProfiles;
use compositor_core::shell::ShellRequest;

/// `key_profiles_begin`: a new table starts; the rows of one that was not ended are dropped.
pub fn on_key_profiles_begin(part: &mut BardoShellPart) {
    part.key_rows = Some(Vec::new());
}

/// `key_profile`: one more row of the table being made. Without a begin, or past the most rows a
/// table keeps, it is ignored.
pub fn on_key_profile(part: &mut BardoShellPart, app_id: String, profile: String) {
    if let Some(rows) = part.key_rows.as_mut()
        && rows.len() < KeyProfiles::MAX_ROWS
    {
        rows.push((app_id, profile));
    }
}

/// `key_profiles_end`: the table the rows made, with `shell` as the profile of the shell's own
/// surfaces, replaces the one in force. Nothing without a begin.
#[must_use]
pub fn on_key_profiles_end(part: &mut BardoShellPart, shell: &str) -> Vec<Event> {
    part.key_rows
        .take()
        .map(|rows| {
            let table = KeyProfiles::from_rows(
                rows.iter()
                    .map(|(app, profile)| (app.as_str(), profile.as_str())),
                shell,
            );
            Event::Shell(ShellRequest::KeyProfiles(table))
        })
        .into_iter()
        .collect()
}
