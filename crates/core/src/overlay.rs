//! Starts a game with its mods layered over the game folder, so that nothing
//! is ever written into the real folder.
//!
//! The game runs in its own user and mount namespace, where the game folder
//! is an overlay: the plan's files on top, the real folder beneath, and a
//! folder of the store catching whatever the game writes.

use std::ffi::{CString, OsString};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

use crate::game::GameDef;
use crate::links::LinkError;
use crate::plan::Plan;
use crate::proton::{self, ProtonError};
use crate::steam::Install;
use crate::store::Store;
use crate::view;

#[derive(Debug, thiserror::Error)]
pub enum OverlayError {
    #[error(transparent)]
    Proton(#[from] ProtonError),
    #[error(transparent)]
    Link(#[from] LinkError),
    #[error("{action} {path}: {source}")]
    Io {
        action: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(
        "cannot start the game with its mods layered in: {0}. This needs unprivileged user namespaces, which some systems switch off"
    )]
    Spawn(std::io::Error),
}

fn io(action: &'static str, path: &Path) -> impl FnOnce(std::io::Error) -> OverlayError {
    let path = path.to_owned();
    move |source| OverlayError::Io {
        action,
        path,
        source,
    }
}

/// Starts the game with `plan` applied and returns the running process.
pub fn launch(
    store: &Store,
    game: &GameDef,
    install: &Install,
    plan: &Plan,
) -> Result<Child, OverlayError> {
    let view = view::build(store, &game.id, plan)?;
    let scratch = store.work_dir(&game.id, "overwrite-work");
    std::fs::create_dir_all(&scratch).map_err(io("cannot create", &scratch))?;

    let run = proton::command(game, install)?;
    let mut command = Command::new(&run.program);
    command
        .args(&run.args)
        .envs(run.env.iter().map(|(k, v)| (k, v)));
    if let Some(overrides) = dll_overrides(plan) {
        command.env("WINEDLLOVERRIDES", overrides);
    }

    let options = format!(
        "lowerdir={}:{},upperdir={},workdir={},userxattr",
        escape(&view.files),
        escape(&install.dir),
        escape(&view.written),
        escape(&scratch)
    );
    let mount = Mount {
        target: c_string(install.dir.as_os_str().as_bytes()),
        options: c_string(options.as_bytes()),
        // SAFETY: these two calls only read the process's own ids.
        uid_map: c_string(format!("{0} {0} 1", unsafe { libc::getuid() }).as_bytes()),
        gid_map: c_string(format!("{0} {0} 1", unsafe { libc::getgid() }).as_bytes()),
    };
    // SAFETY: the closure runs in the forked child before exec. It only makes
    // system calls on values prepared above and allocates nothing.
    unsafe { command.pre_exec(move || mount.enter()) };
    command.spawn().map_err(OverlayError::Spawn)
}

/// Wine prefers its own copy of a system DLL over one beside the game, so a
/// mod's DLL in the game folder is only loaded if Wine is told to use it.
fn dll_overrides(plan: &Plan) -> Option<OsString> {
    let names: Vec<String> = plan
        .files
        .keys()
        .filter(|path| path.parent() == Some(Path::new("")))
        .filter(|path| {
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("dll"))
        })
        .filter_map(|path| Some(format!("{}=n,b", path.file_stem()?.to_string_lossy())))
        .collect();
    if names.is_empty() {
        return None;
    }
    let mut overrides = OsString::from(names.join(";"));
    if let Some(existing) = std::env::var_os("WINEDLLOVERRIDES") {
        overrides.push(";");
        overrides.push(existing);
    }
    Some(overrides)
}

/// Mount options are separated by commas and overlay layers by colons, so
/// both must be escaped inside a path.
fn escape(path: &Path) -> String {
    let mut escaped = String::new();
    for c in path.to_string_lossy().chars() {
        if matches!(c, '\\' | ',' | ':') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

fn c_string(bytes: &[u8]) -> CString {
    CString::new(bytes).expect("paths and numbers hold no NUL byte")
}

struct Mount {
    target: CString,
    options: CString,
    uid_map: CString,
    gid_map: CString,
}

impl Mount {
    /// Moves the calling process into new namespaces and mounts the overlay
    /// over the game folder. The process keeps its own user id, and the
    /// rights it holds inside the namespace end when the game is exec'd,
    /// which the Steam runtime's sandbox insists on.
    fn enter(&self) -> std::io::Result<()> {
        // SAFETY: plain system calls on NUL-terminated strings owned by `self`.
        unsafe {
            check(libc::unshare(libc::CLONE_NEWUSER | libc::CLONE_NEWNS))?;
            write_file(c"/proc/self/setgroups", c"deny")?;
            write_file(c"/proc/self/uid_map", &self.uid_map)?;
            write_file(c"/proc/self/gid_map", &self.gid_map)?;
            check(libc::mount(
                c"overlay".as_ptr(),
                self.target.as_ptr(),
                c"overlay".as_ptr(),
                0,
                self.options.as_ptr().cast(),
            ))?;
            // Entered after mounting: a working directory taken earlier would
            // still be the real folder, hidden beneath the overlay.
            check(libc::chdir(self.target.as_ptr()))
        }
    }
}

fn check(result: libc::c_int) -> std::io::Result<()> {
    if result == -1 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// # Safety
/// Must only be called between fork and exec: it uses raw file descriptors.
unsafe fn write_file(path: &std::ffi::CStr, contents: &std::ffi::CStr) -> std::io::Result<()> {
    unsafe {
        let fd = libc::open(path.as_ptr(), libc::O_WRONLY);
        check(fd)?;
        let bytes = contents.to_bytes();
        let written = libc::write(fd, bytes.as_ptr().cast(), bytes.len());
        let result = if written == bytes.len() as isize {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        };
        libc::close(fd);
        result
    }
}
