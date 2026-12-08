//! Every config the desktop ships (the vendor file and the shell session's layer) parses with no
//! warnings and lays over the built-in mapping with none either.

use std::fs;
use std::path::PathBuf;

use super::*;

fn dist_tomls() -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    [
        "packaging/dist/key-remap.toml",
        "crates/shell/dist/key-remap/key-remap.toml",
    ]
    .iter()
    .map(|file| root.join(file))
    .collect()
}

#[test]
fn every_dist_toml_parses_and_resolves_with_no_warnings() {
    for path in dist_tomls() {
        let text = fs::read_to_string(&path).expect("a dist file is UTF-8 text");
        let (layer, warnings) = ConfigLayer::parse(&text, ConfigSource::System);
        assert_eq!(warnings, vec![], "{} parses cleanly", path.display());
        let (defaults, default_warnings) = builtin();
        assert_eq!(default_warnings, vec![]);
        let (_, resolve_warnings) = resolve(&[defaults, layer]);
        assert_eq!(
            resolve_warnings,
            vec![],
            "{} resolves over the defaults",
            path.display()
        );
    }
}
