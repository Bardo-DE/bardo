# Personal configuration

Your own choices go in a TOML file. The compositor reads three files, each overriding the one
before it. The first is what the desktop ships; leave it alone and override it in the others.

1. `/usr/lib/bardo/key-remap/key-remap.toml`: what the desktop ships (the shell's Caps Lock rule).
2. `/etc/bardo/key-remap/key-remap.toml`: machine-wide, reloaded when saved. The compositor uses it
   only when root owns it and nobody else can change it, or any folder above it: make it with
   `sudo` and mode `644`. A file anyone else could write is ignored, and the log says so (the
   vendor file is judged the same way).
3. `~/.config/bardo/key-remap/key-remap.toml`: yours alone, reloaded when saved.

## What your own file may say

The compositor keeps from your file only rules that need a modifier held (Command, Option,
Control or Shift) and write one stroke, and at most 256 of them; the rest are reported and left
out. A rule on a key pressed alone, a rule whose `then` is a list of strokes or `[]`, and a long
list all belong in `/etc/bardo/key-remap/key-remap.toml`, which is not cut down. An
administrator who wants lists in your file too sets this in the machine file:

```toml
[user_layer]
sequences = true
```

A layer overrides per trigger: only the chords it lists change, the rest of the layer below
stays. For example, to make Cmd+H a plain Ctrl+H:

```toml
# ~/.config/bardo/key-remap/key-remap.toml
[profile.default]
rules = [
  { when = "command+h", then = "ctrl+h" },
]
```

A bad value is logged and ignored.

## Chords that keep a modifier down: `hold`

An app switcher stays open while its modifier is held, and closes the moment it goes up. A rule
whose output is a single stroke takes `hold`:

| `hold` | The stroke's modifiers |
| --- | --- |
| `restore` (default) | come up with the key; the held roles' own outputs are put back |
| `while_held` | belong to the Command or Option or Control key you are holding, and come up only when it does |

With `while_held`, holding Cmd and pressing Tab, Tab, Shift+Tab sends the modifier once, then
Tab, Tab, Shift+Tab under it, with no Ctrl in between; releasing Cmd releases the modifier. Any
chord written with a held non-Shift role works, so a desktop whose switcher is on Super says:

```toml
# the switcher on Super+Tab, open while Cmd is held
[profile.default]
rules = [
  { when = "command+tab", then = "super+tab", hold = "while_held" },
  { when = "command+shift+tab", then = "super+shift+tab", hold = "while_held" },
]
```

Without `hold`, Super goes up after each Tab and the switcher commits at once. A trigger with
no held non-Shift role (`shift+y`) has nothing to own the modifier and behaves as `restore`.

## Keyboard layout

Keyboards with a Mac/Windows switch (Keychron and others) look identical to the computer in both
positions, so they are treated as PC keyboards until you say otherwise. Find the id with `libinput list-devices`
(or `evtest`), then:

```toml
# Keychron K5 Max with its switch on Mac, over USB or Bluetooth
[[device]]
match = "3434:0a53"        # vendor:product in hex, or the exact device name
layout = "apple"           # "apple" or "pc"
```

Prefer the id: the device name differs between USB and Bluetooth. If Cmd and Option behave
swapped, the layout is wrong.

## Caps Lock as the input-method switch

As on macOS: Caps Lock switches input source (fcitx5's trigger is Ctrl+Space), Shift+Caps Lock is
the real Caps Lock. The desktop ships the first rule below in
`/usr/lib/bardo/key-remap/key-remap.toml`. To change it, put this in the machine file,
`/etc/bardo/key-remap/key-remap.toml`: your own file has it cut down, and a rule on Caps Lock
alone, with no modifier held, is left out of it (the log says so), and so is a rule on Shift and
a key, such as `shift+capslock`: Shift is held for every capital letter, so only Command, Option
and Control make a shortcut in your own file. Both rules below belong in the machine file.

```toml
[profile.default]
rules = [
  { when = "capslock", then = "ctrl+space" },
  { when = "shift+capslock", then = "capslock" },
]
```

The Caps Lock key never toggles the lock unless you set it with Shift+Caps Lock.

## Terminals

In a terminal, Command is Ctrl+Shift, never plain Ctrl, so Cmd+D is not end-of-file. To change a
shortcut in every terminal, set it in `[profile.terminal]`, not `[profile.default]`:

```toml
[profile.terminal]
rules = [
  { when = "command+k", then = "ctrl+l" },   # Cmd+K clears the screen
]
```

## Apps that read the keymap themselves

temor and every Bardo app resolve Cmd through the chord keymap, so they must see it unchanged: the
`terminal` profile writes Cmd+D and Cmd+Shift+D both as Ctrl+Shift+D, and a keymap-aware terminal
could not tell a right split from a downward one. The `keymap-aware` profile writes Cmd as Super
and leaves Cmd+letter alone. temor gets it by default. To give it to another app, an app declares
`X-Key-Remap-Profile=keymap-aware` in its desktop entry, or you override it in the shell's
settings. To change one chord for those apps:

```toml
[profile.keymap-aware]
rules = [
  { when = "command+h", then = "super+h" },   # Cmd+H reaches the app instead of the desktop's rule
]
```
