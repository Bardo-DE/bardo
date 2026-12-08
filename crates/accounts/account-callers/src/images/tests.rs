use super::*;

#[test]
fn a_daemon_is_installed_under_each_root_and_a_program_in_bin() {
    assert_eq!(
        installed(Install::Libexec, "bardo-syncd"),
        [
            "/usr/libexec/bardo/bardo-syncd",
            "/usr/local/libexec/bardo/bardo-syncd",
            "/opt/bardo/releases/*/libexec/bardo/bardo-syncd",
        ]
    );
    assert_eq!(
        installed(Install::Bin, "bardo-shell")[0],
        "/usr/bin/bardo-shell"
    );
}

#[test]
fn only_a_plain_service_name_is_a_daemon() {
    let cases = [
        ("bardo-syncd.service", Some("bardo-syncd")),
        ("bardo-agent.service", Some("bardo-agent")),
        ("org.bardo.Settings.service", None),
        ("bardo-shell.scope", None),
        (".service", None),
        ("Syncd.service", None),
        ("a/b.service", None),
    ];
    for (unit, want) in cases {
        assert_eq!(daemon_name(unit), want, "{unit}");
    }
}
