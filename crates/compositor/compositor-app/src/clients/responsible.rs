//! The app responsible for a program, the way macOS names it: a privacy question is asked about,
//! and its answer kept for, the app the person launched that the program runs in, not the program
//! itself. A script or a tool run in a terminal tab is asked as the terminal; a build fresh from
//! the compiler, as the terminal it was run from. Nothing here knows any particular app.
//!
//! Who is responsible is read from the cgroup the program sits in, which names the app that
//! started it (`app-<id>-….scope`, a launcher's convention) or a login outside the desktop
//! (`session-<id>.scope`). A unit name is a claim any process of the same user can make, so an
//! app's claim counts only when it is backed (`caller_identity_core::backed_entry`): the app is
//! installed by the system, its program is root-owned, and the program is an ancestor of the
//! client. That is a speed bump, not a boundary: a same-user process can run the real program
//! under a preloaded library, and can edit the person's book of answers anyway. What it stops is
//! the cheap forgery of a scope named after an app the program is not below.
//!
//! A sandbox's identity is never replaced by a scope: only a program the system owns (or one
//! nothing can be remembered about, a build the person can write) is looked at, and only when it
//! shows no sandbox metadata. The desktop's own services, which the table proves, keep their
//! standing.

use super::standing::image_path;
use caller_identity_core::{
    CgroupPath, Facts, Home, ProcFs, SandboxFacts, UnitName, backed_entry, home_of,
};
use compositor_core::privilege::{ClientStanding, DesktopAppId, Responsible};
use std::io;
use std::path::Path;

/// The folders desktop entries of the system's apps are installed in: only an administrator can
/// change them.
const ENTRY_DIRS: [&str; 2] = ["/usr/share/applications", "/usr/local/share/applications"];

/// The folders a bare program name in an entry's `Exec` line is looked for in.
const BIN_DIRS: [&str; 3] = ["/usr/bin", "/usr/local/bin", "/bin"];

/// The most bytes of the compositor's own cgroup file read.
const OWN_CGROUP_CAP: u64 = 4096;

/// The login session the compositor itself runs in, when it runs in one (started from a text
/// console or over ssh): the programs of that session are the desktop's own, not a login outside
/// it. Nothing when the compositor runs as a service, or its cgroup cannot be read.
pub(super) fn own_session<P: ProcFs + ?Sized>(fs: &P) -> Option<UnitName> {
    match read_own(fs) {
        Ok(cgroup) => match home_of(&cgroup) {
            Some(Home::Login(session)) => Some(session),
            Some(Home::App(_)) | None => None,
        },
        Err(error) => {
            tracing::warn!(%error, "the compositor's own control group could not be read; a login it runs in counts as outside the desktop");
            None
        }
    }
}

fn read_own<P: ProcFs + ?Sized>(fs: &P) -> io::Result<CgroupPath> {
    let bytes = fs.read_capped(&fs.proc_root().join("self/cgroup"), OWN_CGROUP_CAP)?;
    let text = String::from_utf8(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    CgroupPath::from_proc(&text).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// `standing`, or the app responsible for the program when its control group names one that is
/// backed (see the module's comment), or the login outside the desktop it runs in (a login
/// session's scope is made by the login manager, which `home_of` only accepts directly under the
/// user's slice, where a user's own manager cannot make one). `own` is the compositor's own login
/// session.
pub(super) fn responsible<P: ProcFs + ?Sized>(
    fs: &P,
    own: Option<&UnitName>,
    facts: &Facts,
    standing: ClientStanding,
) -> ClientStanding {
    let exe = match &standing {
        ClientStanding::Program { exe } => Some(exe.clone()),
        ClientStanding::Unverified { .. } => image_path(&facts.exe),
        ClientStanding::Service { .. }
        | ClientStanding::Sandboxed { .. }
        | ClientStanding::Responsible { .. } => return standing,
    };
    if facts.sandbox != SandboxFacts::Native {
        return standing;
    }
    match claimed(fs, own, facts) {
        Some(who) => ClientStanding::Responsible { who, exe },
        None => standing,
    }
}

/// Who `facts`' control group names, when the claim holds.
fn claimed<P: ProcFs + ?Sized>(
    fs: &P,
    own: Option<&UnitName>,
    facts: &Facts,
) -> Option<Responsible> {
    match home_of(&facts.cgroup)? {
        Home::App(candidates) => {
            let entries: Vec<&Path> = ENTRY_DIRS.iter().map(Path::new).collect();
            let bins: Vec<&Path> = BIN_DIRS.iter().map(Path::new).collect();
            let entry = backed_entry(fs, &entries, &bins, facts.pid, &candidates)?;
            match DesktopAppId::parse(entry.as_str()) {
                Ok(app) => Some(Responsible::App(app)),
                Err(error) => {
                    tracing::debug!(%error, "an installed app's id is not one the book can hold");
                    None
                }
            }
        }
        Home::Login(session) => (own != Some(&session)).then_some(Responsible::Login),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use caller_identity_core::{Exe, ExePath, FileTrust, Follow, Pid, Pin, Uid, Writer};
    use compositor_core::privilege::{Engine, ProgramPath, SandboxAppId, ServiceRole};
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    /// The files of a machine in memory: what the check reads, nothing of the real one.
    #[derive(Default)]
    struct Machine(BTreeMap<PathBuf, Vec<u8>>, BTreeMap<PathBuf, PathBuf>);

    impl Machine {
        fn file(mut self, path: &str, text: &str) -> Machine {
            self.0.insert(path.into(), text.as_bytes().to_vec());
            self
        }

        fn process(mut self, pid: u32, parent: u32, exe: &str) -> Machine {
            let stat = format!("{pid} (x) S {parent} {pid} 0\n");
            self.0
                .insert(format!("/proc/{pid}/stat").into(), stat.into_bytes());
            self.1.insert(format!("/proc/{pid}/exe").into(), exe.into());
            self
        }
    }

    impl ProcFs for Machine {
        fn proc_root(&self) -> &Path {
            Path::new("/proc")
        }

        fn read_capped(&self, path: &Path, _cap: u64) -> io::Result<Vec<u8>> {
            self.0
                .get(path)
                .cloned()
                .ok_or_else(|| io::ErrorKind::NotFound.into())
        }

        fn read_link(&self, path: &Path) -> io::Result<PathBuf> {
            self.1
                .get(path)
                .cloned()
                .ok_or_else(|| io::ErrorKind::NotFound.into())
        }

        fn trust_of(&self, path: &Path, _follow: Follow) -> io::Result<FileTrust> {
            let known = self
                .0
                .keys()
                .chain(self.1.keys())
                .any(|k| k.starts_with(path));
            // Everything under /home is the person's.
            match (known, path.starts_with("/home")) {
                (false, _) => Err(io::ErrorKind::NotFound.into()),
                (true, true) => Ok(FileTrust::Writable(Writer::Other)),
                (true, false) => Ok(FileTrust::RootOnly),
            }
        }

        fn list_dir(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
            Ok(self
                .0
                .keys()
                .filter(|file| file.parent() == Some(path))
                .cloned()
                .collect())
        }
    }

    const TAB: &str = "/user.slice/user-1000.slice/user@1000.service/app.slice/app-ghostty-surface-transient-77.scope";
    const SSH: &str = "/user.slice/user-1000.slice/session-c15.scope";

    /// Ghostty installed, and a python in a shell in one of its tabs.
    fn machine() -> Machine {
        Machine::default()
            .file(
                "/usr/share/applications/com.mitchellh.ghostty.desktop",
                "[Desktop Entry]\nName=Ghostty\nExec=/usr/bin/ghostty --gtk-single-instance=true\n",
            )
            .file("/usr/bin/ghostty", "")
            .process(300, 200, "/usr/bin/python3.13")
            .process(200, 100, "/usr/bin/zsh")
            .process(100, 1, "/usr/bin/ghostty")
    }

    fn facts(cgroup: &str, exe: Exe, sandbox: SandboxFacts) -> Facts {
        Facts {
            pid: Pid::new(300).expect("a pid"),
            uid: Uid::new(1000),
            cgroup: CgroupPath::new(cgroup).expect("a cgroup path"),
            exe,
            sandbox,
            unit: None,
            pin: Pin::AtConnect,
        }
    }

    fn read(path: &str, trust: FileTrust) -> Exe {
        Exe::Read {
            path: ExePath::new(path).expect("a path"),
            trust,
        }
    }

    fn program(path: &str) -> ClientStanding {
        ClientStanding::Program {
            exe: ProgramPath::parse(path).expect("a path"),
        }
    }

    fn ghostty() -> Responsible {
        Responsible::App(DesktopAppId::parse("com.mitchellh.ghostty").expect("an id"))
    }

    #[test]
    fn an_interpreter_in_an_apps_tab_is_the_app() {
        let native = facts(
            TAB,
            read("/usr/bin/python3.13", FileTrust::RootOnly),
            SandboxFacts::Native,
        );
        let got = responsible(&machine(), None, &native, program("/usr/bin/python3.13"));
        assert_eq!(
            got,
            ClientStanding::Responsible {
                who: ghostty(),
                exe: ProgramPath::parse("/usr/bin/python3.13").ok(),
            }
        );
    }

    #[test]
    fn a_build_the_person_can_write_is_the_app_it_ran_in() {
        let built = "/home/me/build/debug/app";
        let native = facts(
            TAB,
            read(built, FileTrust::Writable(Writer::Other)),
            SandboxFacts::Native,
        );
        let unverified = ClientStanding::Unverified {
            exe_name: Some("app".to_owned()),
        };
        let got = responsible(&machine(), None, &native, unverified);
        assert_eq!(
            got,
            ClientStanding::Responsible {
                who: ghostty(),
                exe: ProgramPath::parse(built).ok(),
            }
        );
    }

    #[test]
    fn a_claim_nothing_backs_leaves_the_program_as_it_was() {
        // The scope names an app that is installed, but nothing of it is above the client.
        let elsewhere = machine()
            .process(200, 50, "/usr/bin/zsh")
            .process(50, 1, "/usr/bin/sshd");
        let native = facts(
            TAB,
            read("/usr/bin/python3.13", FileTrust::RootOnly),
            SandboxFacts::Native,
        );
        let was = program("/usr/bin/python3.13");
        assert_eq!(responsible(&elsewhere, None, &native, was.clone()), was);
        // The scope names an app that is not installed.
        let unknown = facts(
            "/app.slice/app-nothing-here-1.scope",
            read("/usr/bin/python3.13", FileTrust::RootOnly),
            SandboxFacts::Native,
        );
        assert_eq!(responsible(&machine(), None, &unknown, was.clone()), was);
    }

    #[test]
    fn a_sandbox_and_a_desktop_service_keep_their_standing() {
        let flatpak = facts(
            TAB,
            Exe::Hidden,
            SandboxFacts::Flatpak {
                app: "org.gnome.Loupe".to_owned(),
            },
        );
        let sandboxed = ClientStanding::Sandboxed {
            app: SandboxAppId::parse("org.gnome.Loupe").expect("an id"),
            engine: Engine::Flatpak,
        };
        assert_eq!(
            responsible(&machine(), None, &flatpak, sandboxed.clone()),
            sandboxed
        );
        // A sandbox's own metadata beside a program standing: nothing is replaced either.
        let disagreeing = ClientStanding::Unverified { exe_name: None };
        assert_eq!(
            responsible(&machine(), None, &flatpak, disagreeing.clone()),
            disagreeing
        );
        let native = facts(
            TAB,
            read("/usr/bin/python3.13", FileTrust::RootOnly),
            SandboxFacts::Native,
        );
        let service = ClientStanding::Service {
            role: ServiceRole::parse("shell").expect("a role"),
            exe: None,
        };
        assert_eq!(
            responsible(&machine(), None, &native, service.clone()),
            service
        );
    }

    #[test]
    fn a_login_outside_the_desktop_is_one_app_but_the_compositors_own_login_is_not() {
        let native = facts(
            SSH,
            read("/usr/bin/python3.13", FileTrust::RootOnly),
            SandboxFacts::Native,
        );
        let got = responsible(&machine(), None, &native, program("/usr/bin/python3.13"));
        assert_eq!(
            got,
            ClientStanding::Responsible {
                who: Responsible::Login,
                exe: ProgramPath::parse("/usr/bin/python3.13").ok(),
            }
        );
        let own = UnitName::new("session-c15.scope").expect("a unit");
        let was = program("/usr/bin/python3.13");
        assert_eq!(
            responsible(&machine(), Some(&own), &native, was.clone()),
            was
        );
    }

    #[test]
    fn the_compositors_own_login_is_read_from_its_control_group() {
        let session = Machine::default().file("/proc/self/cgroup", &format!("0::{SSH}\n"));
        assert_eq!(
            own_session(&session),
            Some(UnitName::new("session-c15.scope").expect("a unit"))
        );
        let service = Machine::default().file(
            "/proc/self/cgroup",
            "0::/user.slice/user-1000.slice/user@1000.service/app.slice/bardo-compositor.service\n",
        );
        assert_eq!(own_session(&service), None);
        assert_eq!(own_session(&Machine::default()), None);
    }
}
