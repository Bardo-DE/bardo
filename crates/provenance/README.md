# prov

Provenance for the action router: who acted (`Actor`), what an action does (`Effect`), and the
labels that follow data (integrity, confidentiality, source).

Used by the actions service, the shell, the Settings app and files, each pinned by git rev. Its ids come from
`account-core`, pinned at the same the accounts rev as every consumer (the accounts service moves first, then prov).

Moved out of the accounts service on 2026-10-28, unchanged since the accounts service dcc16ada.

Licence: MIT OR Apache-2.0.
