//! Which kinds of thing the installed apps open in their own windows.

use std::collections::BTreeSet;

use action_manifest::{ValidManifest, Visibility};

use super::model::Opener;

/// The kinds of thing each of `manifests` opens: those whose app declares the kind's open
/// action (`action_manifest::open_name`). An app that is host-only is not listed.
#[must_use]
pub fn openers_of(manifests: &[ValidManifest]) -> BTreeSet<Opener> {
    manifests
        .iter()
        .map(ValidManifest::manifest)
        .filter(|manifest| manifest.visibility == Visibility::Everyone)
        .flat_map(|manifest| {
            manifest
                .entities
                .iter()
                .filter(|entity| manifest.open_of(&entity.kind).is_some())
                .map(|entity| Opener {
                    app: manifest.app.clone(),
                    kind: entity.kind.clone(),
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use action_manifest::{Manifest, validate};

    use super::openers_of;

    fn manifest(visibility: &str) -> action_manifest::ValidManifest {
        let text = format!(
            r#"
vocab = 1
app = "org.bardo.Mail"
visibility = "{visibility}"

[[entities]]
kind = "mail.thread"
label = "Thread"
plural = "Threads"
icon = "mail"
class = "mail"
index = true
titles = {{ kind = "third_party", v = {{ kind = "mail" }} }}
props = []

[[actions]]
name = "mail.thread.open"
label = "Open"
on = {{ kind = "one", v = "mail.thread" }}
effect = "read"
classes = []
undo = false
reach = "hidden"
latency = "quick"
result = {{ kind = "nothing" }}
keys = {{ kind = "none" }}
lasting = "no"
dry_run = "none"
params = []
"#
        );
        let parsed: Manifest = toml::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
        validate(parsed).unwrap_or_else(|e| panic!("{e:?}"))
    }

    #[test]
    fn an_app_for_everyone_is_listed() {
        assert_eq!(openers_of(&[manifest("everyone")]).len(), 1);
    }

    #[test]
    fn a_host_only_app_is_not_listed() {
        assert!(openers_of(&[manifest("host_only")]).is_empty());
    }
}
