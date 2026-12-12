# Architecture

The chord keymap is the one place keymap nouns live: actions, modifiers, chords, platforms, conventions,
the resolver. `CONVENTIONS.md` points to the shared style guides,
`FINDINGS.md` the open items and standing facts, `CONSUMING.md` how a toolkit and an app use it.

## 1. Crate map

| Crate | Path | Purpose | May depend on |
|---|---|---|---|
| `key-types` | `crates/keymap/key-types` | the key vocabulary: evdev `KeyCode` and its names and DOM codes, `Modifier`/`Modifiers`, `Keysym` with its names and the logical keys it means | `keyboard-types`, `xkeysym`; `serde` behind the `serde` feature |
| `keymap` | `crates/keymap` | the pure core | `thiserror`; `serde` behind the `serde` feature |
| `keymap-kde` | `crates/keymap-kde` | `KdeSource`, `parse_kdeglobals` | `keymap` |
| `keymap-gnome` | `crates/keymap-gnome` | `GnomeSource`, `parse_dconf_dump`, `parse_accelerator` | `keymap` |

Edges: every source crate depends on `keymap` (and a file-reading one on `base-fs`); `keymap` depends on no
workspace crate. The core is I/O-free by design and `cargo xtask check layers` keeps it so (rules in `layers.toml` at the bardo root).
`cargo xtask check layers` asserts the core reaches no I/O, runtime, bus,
file-watching or plist crate (nor `base-fs`). The only file reads are in `KdeSource::load` and
`GnomeSource::load` (a path injected by the caller), and both go through `base_fs::read_text_capped`. The core reads no environment either: `detect` takes the lookup, and the caller (`ui-blitz` for the platform, `ui-blitz-desktop`'s `keymap_detect` for the desktop's settings) hands in `std::env::var`. Our desktop's source is not here: the key remap implements
`KeymapSource` in its own repo.

## 2. Core modules (`crates/keymap/src`)

Layers, lowest first; a module imports from its own layer or a lower one.

| Layer | Modules | Holds |
|---|---|---|
| L0 vocabulary | `modifier`, `key`, `standard_action`, `reach`, `action` | `CHORD_MODIFIERS` (over keyboard-types' `Modifiers`), `Key` (keyboard-types' key narrowed to one character), `StandardAction`, `SpaceNumber`, `Reach`, `Action`, `AppAction`, `AppId` |
| L1 chords | `chord`, `chord_text`, `platform`, `detect` | `Chord`, `DefaultChord`, parse and display, `Platform`, `Desktop`, `Context`, `detect` |
| L2 data | `convention/`, `reserved` | per-platform default chords, per-platform reserved chords |
| L3 input | `key_input` | `KeyInput`, `KeyInput::from_logical`, `normalise`, `normalise_in` |
| L4 keymap | `keymap/` (`layers`, `effective`, `resolved`, `register`, `registration`, `conflict`), `overrides`, `source`, `keyfile` | `Keymap`, `Registration`, `Conflict`, `Overrides`, `KeymapSource`, `SystemBinding` |
| edge | `serde_support` (feature `serde`) | string forms for stored types |

## 3. The one-home table

| Concept | Home |
|---|---|
| what Primary means on a platform and context | `Platform::primary` |
| chord modifier narrowing, shifted-symbol folding | `Chord::new`, `modifier::chord_modifiers`, `KeyInput::normalise` |
| default chords | `convention/` (one file per platform family) |
| chords an app may not take | `reserved.rs` |
| which binding wins | `keymap/effective.rs` (layers: convention, app, system, person, forgone) |
| which standard actions an app may give up | `StandardAction::reach` in `reach.rs`; `Registration::forgo` |
| a fallback default per context | `Binding` in `keymap/layers.rs` |
| Primary input alias in a terminal (our desktop: Ctrl+Shift), Primary form test | `Platform::primary_alias`, `KeyInput::normalise_in`, `Keymap::is_primary_form` |
| which keys a text field or terminal keeps | `Chord::belongs_to_text_field`, `Chord::is_plain_ctrl`, applied in `keymap/effective.rs` |
| chord text and per-platform display | `chord_text/` |
| the person's overrides format | `overrides.rs` |
| `[group]`/`key=value` reading | `keyfile.rs` |
| reading any file that belongs to someone else (open without blocking, regular files only, size limit, UTF-8) | `base-fs` (`read_text_capped`) |

## 4. Recipes

Add a standard action: add the variant (documented by what it does, not which key) and its slug to
`NAMED` in `standard_action.rs`, add a row to every table in `convention/` (a chord or `Unbound`
with a reason; the coverage test fails otherwise), bump the count in the two slug tests.

Add a platform family: add the `Platform`/`Desktop` variant, its slug, a `Platform::primary` arm, a display style in `chord_text/`, a reserved list, and a convention file.

Add a source: a new crate depending on `keymap`; parse into `SystemImport`; implement
`KeymapSource::load` as `Keymap::conventional(platform).with_system(import.bindings)`. Read the
settings file with `keymap_file::read_text(path, SETTINGS_FILE_LIMIT)`, never `std::fs::read_to_string`: a
`ReadError::Missing` means nothing was changed (the conventions), any other error becomes
`SourceError::Read`, which the caller logs and skips.

## 5. Repo rules

- Gate: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
  `cargo test --workspace --all-features`, `cargo xtask check layers`.
- No `unsafe` anywhere (`unsafe_code = "forbid"`).
- Deviation from the usual closed-enum style: `StandardAction` and `Action` are `#[non_exhaustive]`,
  because the standard set grows and a consumer outside this crate must not break on a new meaning.
- Tables (conventions, reserved chords, names) are text rows parsed on use; a test reads every row.
