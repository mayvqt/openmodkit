//! Starts a game on Windows with its mods layered over the game folder by
//! usvfs, the virtual file system of Mod Organizer 2: the game's file calls
//! are redirected, and nothing is written into the real folder.
//!
//! usvfs is loaded at run time from beside the program: `usvfs_x64.dll`, plus
//! the `usvfs_x86.dll` and `usvfs_proxy_x86.exe` it uses itself to reach
//! 32-bit games.

use std::ffi::{CString, OsStr, OsString, c_char, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use libloading::Library;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, INFINITE, PROCESS_INFORMATION, STARTUPINFOW, WaitForSingleObject,
};

use crate::game::GameDef;
use crate::links::LinkError;
use crate::plan::Plan;
use crate::steam::Install;
use crate::store::Store;
use crate::view;

/// Link every file below the folder too.
const RECURSIVE: u32 = 0x8;
/// Files created in the destination really go to the source.
const CREATE_TARGET: u32 = 0x4;

type Bool = i32;
type CreateParameters = unsafe extern "C" fn() -> *mut c_void;
type SetInstanceName = unsafe extern "C" fn(*mut c_void, *const c_char);
type FreeParameters = unsafe extern "C" fn(*mut c_void);
type CreateVfs = unsafe extern "system" fn(*const c_void) -> Bool;
type LinkDirectory = unsafe extern "system" fn(*const u16, *const u16, u32) -> Bool;
type DisconnectVfs = unsafe extern "system" fn();
type CreateProcessHooked = unsafe extern "system" fn(
    *const u16,
    *mut u16,
    *const SECURITY_ATTRIBUTES,
    *const SECURITY_ATTRIBUTES,
    Bool,
    u32,
    *const c_void,
    *const u16,
    *const STARTUPINFOW,
    *mut PROCESS_INFORMATION,
) -> Bool;

#[derive(Debug, thiserror::Error)]
pub enum UsvfsError {
    #[error("cannot load {path}: {source}")]
    Load {
        path: PathBuf,
        source: libloading::Error,
    },
    #[error("usvfs could not {0}: {1}")]
    Call(&'static str, std::io::Error),
    #[error(transparent)]
    Link(#[from] LinkError),
}

/// The usvfs library shipped beside this program, if it is there.
pub fn library() -> Option<PathBuf> {
    let beside = std::env::current_exe()
        .ok()?
        .parent()?
        .join("usvfs_x64.dll");
    beside.is_file().then_some(beside)
}

/// A game running inside the virtual file system.
pub struct Running {
    process: HANDLE,
    usvfs: Library,
}

// SAFETY: a process handle may be waited on and closed from any thread.
unsafe impl Send for Running {}

impl Running {
    /// Blocks until the game closes, then takes the virtual file system down.
    pub fn wait(self) -> Result<(), UsvfsError> {
        // SAFETY: `process` is the open handle `launch` received, and the
        // library is still loaded.
        unsafe {
            WaitForSingleObject(self.process, INFINITE);
            CloseHandle(self.process);
            let disconnect: DisconnectVfs = symbol(&self.usvfs, b"usvfsDisconnectVFS\0")?;
            disconnect();
        }
        Ok(())
    }
}

/// Starts the game with `plan` applied. The virtual file system lives in this
/// process, so it must keep running until `Running::wait` returns.
pub fn launch(
    library: &Path,
    store: &Store,
    game: &GameDef,
    install: &Install,
    plan: &Plan,
) -> Result<Running, UsvfsError> {
    let view = view::build(store, &game.id, plan)?;
    let executable = install.dir.join(&game.executable);
    let game_dir = wide(install.dir.as_os_str());
    let mut command_line = wide(&quoted(&executable));
    let environment = environment(game.steam_app_id);
    let instance = CString::new(format!("openmodkit-{}", std::process::id())).expect("no NUL byte");

    // SAFETY: the signatures above are those of usvfs's public header, every
    // pointer passed is to a NUL-terminated buffer that outlives its call,
    // and the two structures are zeroed as CreateProcess expects.
    unsafe {
        let usvfs = Library::new(library).map_err(|source| UsvfsError::Load {
            path: library.to_owned(),
            source,
        })?;
        let create_parameters: CreateParameters = symbol(&usvfs, b"usvfsCreateParameters\0")?;
        let set_instance_name: SetInstanceName = symbol(&usvfs, b"usvfsSetInstanceName\0")?;
        let free_parameters: FreeParameters = symbol(&usvfs, b"usvfsFreeParameters\0")?;
        let create_vfs: CreateVfs = symbol(&usvfs, b"usvfsCreateVFS\0")?;
        let link_directory: LinkDirectory = symbol(&usvfs, b"usvfsVirtualLinkDirectoryStatic\0")?;
        let create_process: CreateProcessHooked = symbol(&usvfs, b"usvfsCreateProcessHooked\0")?;

        let parameters = create_parameters();
        set_instance_name(parameters, instance.as_ptr());
        let created = create_vfs(parameters);
        free_parameters(parameters);
        check(created, "start its file system")?;

        // The mods' files over the game folder, then the folder that catches
        // whatever the game writes there.
        let files = wide(view.files.as_os_str());
        check(
            link_directory(files.as_ptr(), game_dir.as_ptr(), RECURSIVE),
            "layer the mods in",
        )?;
        let written = wide(view.written.as_os_str());
        check(
            link_directory(
                written.as_ptr(),
                game_dir.as_ptr(),
                RECURSIVE | CREATE_TARGET,
            ),
            "set up the folder for the game's own files",
        )?;

        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            ..std::mem::zeroed()
        };
        let mut started: PROCESS_INFORMATION = std::mem::zeroed();
        check(
            create_process(
                std::ptr::null(),
                command_line.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                CREATE_UNICODE_ENVIRONMENT,
                environment.as_ptr().cast(),
                game_dir.as_ptr(),
                &startup,
                &mut started,
            ),
            "start the game",
        )?;
        CloseHandle(started.hThread);
        Ok(Running {
            process: started.hProcess,
            usvfs,
        })
    }
}

/// # Safety
/// `T` must be the function pointer type of the export called `name`.
unsafe fn symbol<T: Copy>(usvfs: &Library, name: &[u8]) -> Result<T, UsvfsError> {
    match unsafe { usvfs.get::<T>(name) } {
        Ok(found) => Ok(*found),
        Err(source) => Err(UsvfsError::Load {
            path: String::from_utf8_lossy(name).trim_end_matches('\0').into(),
            source,
        }),
    }
}

fn check(result: Bool, action: &'static str) -> Result<(), UsvfsError> {
    if result == 0 {
        Err(UsvfsError::Call(action, std::io::Error::last_os_error()))
    } else {
        Ok(())
    }
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

fn quoted(path: &Path) -> OsString {
    let mut quoted = OsString::from("\"");
    quoted.push(path);
    quoted.push("\"");
    quoted
}

/// This process's environment plus the game's Steam id, as the block
/// CreateProcess takes. Without the id a game started outside Steam asks
/// Steam to start it again, which would run it without its mods.
fn environment(steam_app_id: u32) -> Vec<u16> {
    let mut block = Vec::new();
    let ours = ["SteamAppId", "SteamGameId"];
    let inherited =
        std::env::vars_os().filter(|(name, _)| !ours.iter().any(|o| name.eq_ignore_ascii_case(o)));
    let id = OsString::from(steam_app_id.to_string());
    for (name, value) in inherited.chain(ours.map(|name| (name.into(), id.clone()))) {
        block.extend(name.encode_wide());
        block.push(u16::from(b'='));
        block.extend(value.encode_wide());
        block.push(0);
    }
    block.push(0);
    block
}
