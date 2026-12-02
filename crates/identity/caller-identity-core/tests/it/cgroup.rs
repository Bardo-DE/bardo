//! Cgroup paths, unit-name escapes and the names a scope claims.

use caller_identity_core::{
    AppKey, CgroupPath, Home, UnitName, escape_unit, flatpak_scope_in, home_of, scope_app,
    unescape_unit,
};

fn cg(text: &str) -> CgroupPath {
    CgroupPath::new(text).expect("a cgroup path")
}

#[test]
fn the_unified_line_is_picked_out_of_a_hybrid_file() {
    let text = "12:cpu:/x\n1:name=systemd:/y\n0::/user.slice/bardo-shell.service\n";
    let path = CgroupPath::from_proc(text).expect("a path");
    assert_eq!(path.as_str(), "/user.slice/bardo-shell.service");
    assert_eq!(path.leaf(), "bardo-shell.service");
    CgroupPath::from_proc("1:name=systemd:/y\n").unwrap_err();
    CgroupPath::from_proc("0::relative\n").unwrap_err();
}

#[test]
fn only_a_unit_name_is_a_unit_leaf() {
    assert_eq!(
        cg("/a/b/bardo-shell.service")
            .unit_leaf()
            .map(|u| u.to_string()),
        Some("bardo-shell.service".to_owned())
    );
    assert_eq!(
        cg("/a/b/session-3.scope")
            .unit_leaf()
            .map(|u| u.to_string()),
        Some("session-3.scope".to_owned())
    );
    assert!(cg("/a/b/app.slice").unit_leaf().is_none());
    assert!(
        cg("/a/b/bardo-shell.service (deleted)")
            .unit_leaf()
            .is_none()
    );
}

#[test]
fn escapes_round_trip_and_dashes_are_escaped() {
    assert_eq!(escape_unit("org.gnome.Foo-Bar"), "org.gnome.Foo\\x2dBar");
    assert_eq!(escape_unit(".hidden"), "\\x2ehidden");
    for text in ["org.gnome.Foo-Bar", "a_b:c", "x\\y", "plain"] {
        assert_eq!(unescape_unit(&escape_unit(text)).as_deref(), Some(text));
    }
    assert!(unescape_unit("\\x2").is_none());
    assert!(unescape_unit("\\q").is_none());
}

#[test]
fn a_launchers_scope_names_an_app_as_a_claim() {
    let cases = [
        (
            "/user.slice/app.slice/app-org.gnome.Calculator-4242.scope",
            Some("org.gnome.Calculator"),
        ),
        (
            "/user.slice/app.slice/app-gnome-org.gnome.Calculator-4242.scope",
            Some("org.gnome.Calculator"),
        ),
        (
            "/user.slice/app.slice/app-org.x.Foo\\x2dBar-4242.scope",
            Some("org.x.Foo-Bar"),
        ),
        // Flatpak's own scopes name nobody here: the sandbox metadata does.
        (
            "/user.slice/app.slice/app-flatpak-org.mozilla.firefox-4242.scope",
            None,
        ),
        ("/user.slice/app.slice/bardo-shell.service", None),
        ("/user.slice/app.slice/app-org.x.Foo-notaword!.scope", None),
    ];
    for (path, want) in cases {
        let got = scope_app(&cg(path)).map(|k| k.to_string());
        assert_eq!(got.as_deref(), want, "{path}");
    }
}

#[test]
fn a_flatpak_scope_must_spell_the_apps_own_id_and_a_number() {
    let app = AppKey::new("org.mozilla.firefox").expect("an app");
    let cases = [
        (
            "/user.slice/app.slice/app-flatpak-org.mozilla.firefox-1234.scope",
            true,
        ),
        (
            "/user.slice/app.slice/app-flatpak-org.mozilla.firefox-.scope",
            false,
        ),
        (
            "/user.slice/app.slice/app-flatpak-org.mozilla.firefox-12a.scope",
            false,
        ),
        (
            "/user.slice/app.slice/app-flatpak-org.mozilla.thunderbird-1234.scope",
            false,
        ),
        (
            "/user.slice/app.slice/app-org.mozilla.firefox-1234.scope",
            false,
        ),
        ("/user.slice/app.slice/bardo-shell.service", false),
    ];
    for (path, want) in cases {
        assert_eq!(flatpak_scope_in(&cg(path), &app), want, "{path}");
    }
    let dashed = AppKey::new("org.x.Foo-Bar").expect("an app");
    assert!(flatpak_scope_in(
        &cg("/a/app-flatpak-org.x.Foo\\x2dBar-9.scope"),
        &dashed
    ));
}

fn apps(ids: &[&str]) -> Home {
    Home::App(
        ids.iter()
            .map(|id| AppKey::new(id).expect("an app"))
            .collect(),
    )
}

#[test]
fn a_process_claims_the_app_or_the_login_its_units_name() {
    let cases = [
        (
            "Ghostty's own tab scope",
            "/user.slice/user-1000.slice/user@1000.service/app.slice/app-ghostty-surface-transient-1290490.scope",
            Some(apps(&["ghostty", "surface", "transient"])),
        ),
        (
            "the desktop's convention, launcher and id",
            "/user.slice/user-1000.slice/user@1000.service/app.slice/app-gnome-org.gnome.Calculator-4242.scope",
            Some(apps(&["org.gnome.Calculator"])),
        ),
        (
            "the convention without a launcher",
            "/user.slice/user-1000.slice/user@1000.service/app.slice/app-org.gnome.Calculator-4242.scope",
            Some(apps(&["org.gnome.Calculator"])),
        ),
        (
            "a scope the compositor started for a program",
            "/user.slice/user-1000.slice/user@1000.service/app.slice/app-bardo-foot-41-3.scope",
            Some(apps(&["bardo", "foot"])),
        ),
        (
            "an app's service, plain and as an instance",
            "/user.slice/user-1000.slice/user@1000.service/app.slice/app-com.mitchellh.ghostty.service",
            Some(apps(&["com.mitchellh.ghostty"])),
        ),
        (
            "an instance of an autostarted service, with an escaped dash",
            "/user.slice/user-1000.slice/user@1000.service/app.slice/app-geoclue\\x2ddemo\\x2dagent@autostart.service",
            Some(apps(&["geoclue-demo-agent"])),
        ),
        (
            "an app's scope below its service",
            "/user.slice/user-1000.slice/user@1000.service/app.slice/app-org.x.Foo@1.service/app-org.x.Bar-9.scope",
            Some(apps(&["org.x.Foo"])),
        ),
        (
            "Flatpak's own scope names nobody",
            "/user.slice/user-1000.slice/user@1000.service/app.slice/app-flatpak-org.mozilla.firefox-4242.scope",
            None,
        ),
        (
            "a login over ssh",
            "/user.slice/user-1000.slice/session-c15.scope",
            Some(Home::Login(
                UnitName::new("session-c15.scope").expect("a unit"),
            )),
        ),
        (
            "a session scope a user's own manager made is no login",
            "/user.slice/user-1000.slice/user@1000.service/app.slice/session-3.scope",
            None,
        ),
        (
            "a desktop service",
            "/user.slice/user-1000.slice/user@1000.service/app.slice/bardo-shell.service",
            None,
        ),
        (
            "a scope with no random part",
            "/app.slice/app-ghostty.scope",
            None,
        ),
        (
            "a random part that is no word",
            "/app.slice/app-org.x.Foo-not!.scope",
            None,
        ),
        ("an empty name", "/app.slice/app-.service", None),
        ("garbage", "/a/b/c", None),
    ];
    for (what, path, want) in cases {
        assert_eq!(home_of(&cg(path)), want, "{what}");
    }
}

#[test]
fn a_scope_that_is_not_the_conventions_is_no_display_claim() {
    // The display claim (Dock grouping) stays strict: only `[launcher-]<id>-<n>.scope`.
    let path = "/app.slice/app-ghostty-surface-transient-1290490.scope";
    assert_eq!(scope_app(&cg(path)), None);
    let service = "/app.slice/app-org.x.Foo@1.service";
    assert_eq!(scope_app(&cg(service)), None);
}
