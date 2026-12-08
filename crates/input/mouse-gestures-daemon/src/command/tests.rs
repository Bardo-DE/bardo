//! Argument parsing.

use super::{Command, Origin, parse};

#[test]
fn arguments_parse_to_commands() {
    let cases: &[(&str, &[&str], Option<Command>)] = &[
        (
            "no arguments run the daemon on the input service",
            &[],
            Some(Command::Daemon {
                origin: Origin::Service,
            }),
        ),
        (
            "the direct flag runs it without the service",
            &["--direct-uinput"],
            Some(Command::Daemon {
                origin: Origin::Direct,
            }),
        ),
        (
            "probe",
            &["--check-uinput"],
            Some(Command::CheckUinput {
                origin: Origin::Service,
            }),
        ),
        (
            "probe without the service",
            &["--check-uinput", "--direct-uinput"],
            Some(Command::CheckUinput {
                origin: Origin::Direct,
            }),
        ),
        (
            "print config",
            &["--print-config"],
            Some(Command::PrintConfig),
        ),
        (
            "write schema",
            &["--write-schema", "d"],
            Some(Command::WriteSchema { dir: "d".into() }),
        ),
        (
            "write schema without a directory",
            &["--write-schema"],
            None,
        ),
        ("version", &["--version"], Some(Command::Version)),
        ("an unknown verb", &["frobnicate"], None),
    ];
    for (name, args, want) in cases {
        assert_eq!(&parse(args), want, "{name}");
    }
}
