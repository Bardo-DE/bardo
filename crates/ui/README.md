# The desktop's UI crates

The UI library (components, styles, motion, the Blitz host, the harness and lints) lives in
[Bardo-DE/ui](https://github.com/Bardo-DE/ui); bardo depends on it by tag (the root `Cargo.toml`,
`[workspace.dependencies]`). What stays here reads the desktop:

- `ui-settings`: settings files, the schema derive's store side, the portal, `use_environment`.
- `ui-extensions`: finding, listing and reading Extensions (looks, file icons, plugins).
- `ui-desktop`, `ui-blitz-desktop`: the desktop host behind the library's seams.
- `appearance-settings`: the Appearance page's settings.
- `assets/icons/apps`: the app icons; `extensions/`: the Extensions bardo ships;
  `design/22-SETTINGS.md`: every settings key, checked against the schemas by the settings tests.
