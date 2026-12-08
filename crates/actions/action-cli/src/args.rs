//! The command line, as words. This stage knows nothing of any app: it splits the arguments
//! into the command, the global flags and the raw `--param value` pairs. Which app, action and
//! parameters exist is `resolve`'s and `params`'s business, from the manifests.

use crate::exit::ExitError;
use std::collections::BTreeSet;

/// Whether the person asked for JSON; without it, JSON is chosen when stdout is not a terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonFlag {
    /// `--json` was given.
    Asked,
    /// It was not: the terminal decides.
    Auto,
}

/// Which undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoWhich {
    /// This journal row.
    Entry(u64),
    /// `--last`: the newest row of the terminal's own.
    Last,
}

/// One call, as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallArgs {
    /// The app word (a slug or a full name).
    pub app: String,
    /// The action word (without the app's prefix, or the full name).
    pub action: String,
    /// `--dry-run`: print the preview instead of performing the call.
    pub dry_run: bool,
    /// `--<param> <value>`, in order, the flag spelled with underscores.
    pub params: Vec<(String, String)>,
    /// What the action acts on.
    pub targets: Vec<String>,
}

/// What was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `--help`, or nothing at all.
    Help,
    /// `--version`.
    Version,
    /// `apps`.
    Apps,
    /// `<app> --list`.
    List {
        /// The app word.
        app: String,
    },
    /// `describe <app> <action>`.
    Describe {
        /// The app word.
        app: String,
        /// The action word.
        action: String,
    },
    /// `<app> search <text>`.
    Search {
        /// The app word.
        app: String,
        /// The words to find.
        text: String,
    },
    /// `<app> context`.
    Context {
        /// The app word.
        app: String,
    },
    /// `undo <id>` or `undo --last`.
    Undo(UndoWhich),
    /// `<app> <action> …`.
    Call(CallArgs),
    /// `__complete <words…>`: what a shell completes next (the completion files call it).
    Complete(Vec<String>),
}

/// The whole command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    /// What was asked.
    pub command: Command,
    /// `--json`.
    pub json: JsonFlag,
}

/// The flags that take no value.
const SWITCHES: [&str; 6] = ["json", "dry-run", "list", "last", "help", "version"];

#[derive(Default)]
struct Scan {
    positional: Vec<String>,
    params: Vec<(String, String)>,
    /// Which of [`SWITCHES`] were given.
    switches: BTreeSet<&'static str>,
}

impl Scan {
    fn has(&self, switch: &str) -> bool {
        self.switches.contains(switch)
    }
}

fn scan(words: &[String]) -> Result<Scan, ExitError> {
    let mut out = Scan::default();
    let mut iter = words.iter();
    while let Some(word) = iter.next() {
        let Some(flag) = word.strip_prefix("--").filter(|f| !f.is_empty()) else {
            match word.as_str() {
                "-h" => {
                    out.switches.insert("help");
                }
                "--" => out.positional.extend(iter.by_ref().cloned()),
                short if short.len() > 1 && short.starts_with('-') => {
                    return Err(ExitError::usage(format!("unknown option {short}")));
                }
                _ => out.positional.push(word.clone()),
            }
            continue;
        };
        let (name, inline) = match flag.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (flag, None),
        };
        let name = name.replace('_', "-");
        if let Some(switch) = SWITCHES.iter().find(|s| **s == name) {
            out.switches.insert(switch);
        } else {
            let other = name.as_str();
            let value = match inline {
                Some(value) => value,
                None => iter
                    .next()
                    .cloned()
                    .ok_or_else(|| ExitError::usage(format!("--{other} needs a value")))?,
            };
            out.params.push((other.replace('-', "_"), value));
        }
    }
    Ok(out)
}

fn command(scan: &Scan) -> Result<Command, ExitError> {
    let words: Vec<&str> = scan.positional.iter().map(String::as_str).collect();
    let no_flags = |what: &str| -> Result<(), ExitError> {
        if scan.params.is_empty() {
            Ok(())
        } else {
            Err(ExitError::usage(format!("{what} takes no parameters")))
        }
    };
    if scan.has("version") {
        return Ok(Command::Version);
    }
    match words.as_slice() {
        _ if scan.has("help") => Ok(Command::Help),
        [] | ["undo"] if scan.has("last") => Ok(Command::Undo(UndoWhich::Last)),
        [] => Err(ExitError::usage("no command given (try: bardo-do --help)")),
        ["apps"] => no_flags("apps").map(|()| Command::Apps),
        ["apps", ..] => Err(ExitError::usage("apps takes no arguments")),
        ["describe", app, action] => Ok(Command::Describe {
            app: (*app).to_owned(),
            action: (*action).to_owned(),
        }),
        ["describe", ..] => Err(ExitError::usage("usage: bardo-do describe <app> <action>")),
        ["undo", id] => id
            .parse::<u64>()
            .map(|n| Command::Undo(UndoWhich::Entry(n)))
            .map_err(|e| ExitError::usage_because(format!("{id:?} is not an undo id"), &e)),
        ["undo", ..] => Err(ExitError::usage("usage: bardo-do undo <undo-id> | --last")),
        [app] if scan.has("list") => Ok(Command::List {
            app: (*app).to_owned(),
        }),
        [app, "search", text @ ..] if !text.is_empty() => Ok(Command::Search {
            app: (*app).to_owned(),
            text: text.join(" "),
        }),
        [_, "search"] => Err(ExitError::usage("usage: bardo-do <app> search <text>")),
        [app, "context"] => no_flags("context").map(|()| Command::Context {
            app: (*app).to_owned(),
        }),
        [_] => Err(ExitError::usage(
            "usage: bardo-do <app> <action> …, or bardo-do <app> --list",
        )),
        [app, action, targets @ ..] => Ok(Command::Call(CallArgs {
            app: (*app).to_owned(),
            action: (*action).to_owned(),
            dry_run: scan.has("dry-run"),
            params: scan.params.clone(),
            targets: targets.iter().map(|t| (*t).to_owned()).collect(),
        })),
    }
}

/// Reads the command line (without the program name).
///
/// # Errors
///
/// Returns [`Failure`] as a usage failure when the input is not what the action takes; the failure
/// says what is wrong.
pub fn parse(words: &[String]) -> Result<Parsed, ExitError> {
    // A shell's half-typed words (`--`, `-`, `--to=`) are not a command line: they pass as typed.
    if let Some((first, typed)) = words.split_first()
        && first == "__complete"
    {
        return Ok(Parsed {
            command: Command::Complete(typed.to_vec()),
            json: JsonFlag::Auto,
        });
    }
    let scan = scan(words)?;
    let json = if scan.has("json") {
        JsonFlag::Asked
    } else {
        JsonFlag::Auto
    };
    Ok(Parsed {
        command: command(&scan)?,
        json,
    })
}
