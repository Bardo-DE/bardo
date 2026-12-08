# Key remapping

Mac keyboard shortcuts on Linux. The compositor remaps your keyboards so that Command acts as
Control, Option as Alt, Cmd+Left is Home, and so on, and it picks the mapping for the app that
has focus, so terminals get terminal-safe shortcuts. The remapping is plain code
(`key-remap-core`, which does no input or output); the compositor feeds it key events and sends
on what it returns. There is no service to install and no device is taken over: a Bardo session
has the mapping, and nothing else does (not the login screen, a text console or another desktop).

## Before you start

- **Don't change your apps' own shortcuts.** The remap translates Mac shortcuts into the Linux
  ones your apps already have. Rebinding them in the apps as well will break the mapping.
- **Know the emergency chord.** If keys misbehave, press both Shift keys and Esc: remapping
  pauses and every key reaches apps as the keyboard sends it. Press the chord again to resume.
- **Mac/Windows-switch keyboards** (Keychron and others) need a `[[device]]` entry, or Cmd and
  Option come out swapped.

## Default mapping

| Input | Output |
| --- | --- |
| Command, Option, Control | Control, Alt, Super |
| Cmd+Left / Right | Home / End |
| Cmd+Up / Down | Ctrl+Home / Ctrl+End |
| Option+Left / Right | Ctrl+Left / Ctrl+Right |
| Option+Backspace | Ctrl+Backspace |
| Cmd+Backspace | Delete to line start |
| Cmd+Tab, Cmd+` | Alt+Tab, Alt+` (switch apps, windows of one app); the Alt stays down while Cmd is held, so repeated Tab and Shift+Tab walk the switcher |
| Cmd+Q | Alt+F4 |
| Ctrl+A / Ctrl+E | Home / End |

Profiles change this per app:

| Profile | For | Differences |
| --- | --- | --- |
| `terminal` | terminal emulators | Cmd+letter becomes Ctrl+Shift+letter, so Cmd+D is never end-of-file and Ctrl+C still interrupts; Cmd+Backspace kills to line start |
| `ghostty` | Ghostty | `terminal`, plus Ghostty's split, clear and inspector keys |
| `keymap-aware` | apps that read the keymap themselves (temor) | Cmd stays Super, so Cmd+D and Cmd+Shift+D reach the app apart; only the desktop's own chords (Cmd+Tab, Cmd+Space, Cmd+`, Cmd+Q) are rewritten |
| `filemanager` | file managers | Cmd+Backspace trashes the selection; Cmd+arrows navigate |

The shell chooses the profile for each app (from the app's `X-Key-Remap-Profile` desktop entry
key, its settings override, or its category) and sends the whole table of app to profile to the
compositor, once and again when it changes. The compositor switches profile at the moment focus
changes, so Cmd+C into a window that has just taken focus already uses that window's profile.
An app nobody chose a profile for gets `default`.

## Configuration

Settings are read from three files, each overriding the one before, over the built-in defaults:

1. `/usr/lib/bardo/key-remap/key-remap.toml`, what the desktop ships (the shell ships its Caps
   Lock rule here).
2. `/etc/bardo/key-remap/key-remap.toml`, for the whole machine. It is the administrator's.
3. `~/.config/bardo/key-remap/key-remap.toml`, yours (`$XDG_CONFIG_HOME` is honoured).

The compositor reads the first two only when root alone can change them (and every folder above
them); any other file is ignored and the log says so. Your own file is cut down to what a
person's own shortcuts may say: rules that need a modifier held and write one stroke, at most
256 of them. A bad value is logged and ignored; the rest of the file still applies. All three
files are watched: save one and the change applies at once, with no restart.

See [docs/personal-config.md](docs/personal-config.md) for common settings: a keyboard's layout,
Caps Lock as the input-method switch, terminal rules and chords that keep a modifier down.

**Keyboard layout.** Apple keyboards are treated as Apple and everything else as PC. Keyboards
with a Mac/Windows switch look the same to the computer in both positions, so declare them in
your config with a `[[device]]` entry.

## Keymap

Apps resolve their shortcuts through [the chord keymap](https://github.com/Bardo-DE/bardo) and
never check Command or Control themselves. Your own changes live in
`~/.config/bardo/key-remap/keymap` (or `$XDG_CONFIG_HOME/bardo/key-remap/keymap`), one
`action = shortcut` per line (`copy = Primary+Alt+C`, `redo = none`; `#` starts a comment);
Settings writes it and no privilege is needed. An administrator may add machine-wide changes in
`/etc/bardo/key-remap/keymap`; yours win. Both files are watched, and running apps are told when
either changes. A line that cannot be read is skipped and reported; a chord the desktop keeps
for itself (Command+Space, Ctrl+1 to Ctrl+9) is refused with the reason.

`key-remap-client` is what a program links: `KeyRemapSource::standard()` is a
`keymap::KeymapSource` that reads those two files.

## Safety

- The remapping never records keystrokes.
- It is a step inside the compositor, with bounded memory: held keys and the rule list are both
  limited, so a bad file cannot grow it.
- Both Shifts and Esc pause it, and the same chord resumes it.

## Development

`key-remap-core` is the state machine (events in, events out, no input or output);
`compositor-core` runs it as a step between reading a key and delivering it; `compositor-app`
reads and watches the layer files. See ARCHITECTURE.md in `crates/compositor` and
`crates/keymap`.
