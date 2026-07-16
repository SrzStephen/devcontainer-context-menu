//! Windows COM plumbing: an `IExplorerCommand` whose visibility depends on
//! whether the clicked folder has a devcontainer config.

use std::path::{Path, PathBuf};

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

use crate::devcontainer;

/// Fixed CLSID for this shell extension. See plan pre-flight.
pub const CLSID_OPEN_DEVCONTAINER: GUID = GUID::from_u128(0x7b9e4c2a_1f3d_4e5a_8c6b_9d0e1f2a3b4c);

const MENU_TITLE: PCWSTR = w!("Open in Devcontainer");

/// Fixed CLSID for the terminal command. Distinct from CLSID_OPEN_DEVCONTAINER.
/// See plan pre-flight (B48BDE79-E341-414C-A061-FF88C4DE5896).
pub const CLSID_OPEN_DEVCONTAINER_TERMINAL: GUID =
    GUID::from_u128(0xb48bde79_e341_414c_a061_ff88c4de5896);

const MENU_TITLE_TERMINAL: PCWSTR = w!("Open in Devcontainer Terminal");

/// A single `IExplorerCommand` whose behaviour is parameterised by function
/// pointers. Both the "Open in Devcontainer" and "…Terminal" commands are
/// instances of this one struct (see [`DevcontainerCommand::open`] and
/// [`DevcontainerCommand::terminal`]); only the title, CLSID, visibility
/// predicate, and invoke action differ, so the COM plumbing lives in one place.
#[implement(IExplorerCommand)]
pub struct DevcontainerCommand {
    title: PCWSTR,
    clsid: GUID,
    /// Visibility predicate for `GetState`, given the clicked folder.
    state: fn(&Path) -> bool,
    /// Action for `Invoke`, given the clicked folder (surfaces its own errors).
    invoke: fn(&Path),
}

impl DevcontainerCommand {
    /// The "Open in Devcontainer" command: visible whenever the folder has a
    /// devcontainer config; launches VS Code (error dialog on failure).
    pub fn open() -> Self {
        Self {
            title: MENU_TITLE,
            clsid: CLSID_OPEN_DEVCONTAINER,
            state: devcontainer::has_config,
            invoke: invoke_open,
        }
    }

    /// The "Open in Devcontainer Terminal" command: visible only when a config
    /// is present AND the `devcontainer` CLI is on PATH; opens a shell in the
    /// container (no error dialog — the spawned terminal shows failures itself).
    pub fn terminal() -> Self {
        Self {
            title: MENU_TITLE_TERMINAL,
            clsid: CLSID_OPEN_DEVCONTAINER_TERMINAL,
            state: terminal_visible,
            invoke: invoke_terminal,
        }
    }
}

impl IExplorerCommand_Impl for DevcontainerCommand_Impl {
    fn GetTitle(&self, _items: Option<&IShellItemArray>) -> Result<PWSTR> {
        // Return a heap copy; Explorer frees it with CoTaskMemFree.
        Ok(copy_to_pwstr(self.title))
    }

    fn GetIcon(&self, _items: Option<&IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetToolTip(&self, _items: Option<&IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetCanonicalName(&self) -> Result<GUID> {
        Ok(self.clsid)
    }

    fn GetState(&self, items: Option<&IShellItemArray>, _slow: BOOL) -> Result<u32> {
        let enabled = clicked_folder(items).is_some_and(|path| (self.state)(&path));
        if enabled {
            Ok(ECS_ENABLED.0 as u32)
        } else {
            Ok(ECS_HIDDEN.0 as u32)
        }
    }

    fn Invoke(&self, items: Option<&IShellItemArray>, _ctx: Option<&IBindCtx>) -> Result<()> {
        if let Some(path) = clicked_folder(items) {
            (self.invoke)(&path);
        }
        Ok(())
    }

    fn GetFlags(&self) -> Result<u32> {
        Ok(ECF_DEFAULT.0 as u32)
    }

    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        Err(E_NOTIMPL.into())
    }
}

/// Visibility predicate for the terminal command: config present AND CLI on
/// PATH. Cheapest-first — `has_config` (per-folder stats) short-circuits the
/// cached PATH probe so an ordinary folder never touches PATH.
fn terminal_visible(path: &Path) -> bool {
    devcontainer::terminal_state(
        devcontainer::has_config(path),
        devcontainer::devcontainer_cli_available,
    )
}

/// Invoke action for the GUI command: launch VS Code, showing a modal error
/// dialog if it fails (parity with the PS1's `throw`).
fn invoke_open(path: &Path) {
    if let Err(message) = devcontainer::open_in_devcontainer(path) {
        show_error(&message);
    }
}

/// Invoke action for the terminal command: no error dialog — the spawned
/// terminal's error-tail keeps the window open to show failures.
fn invoke_terminal(path: &Path) {
    let _ = devcontainer::open_in_devcontainer_terminal(path);
}

/// Extract the first selected item's filesystem path. For a background click
/// Explorer passes the folder itself as the single item.
fn clicked_folder(items: Option<&IShellItemArray>) -> Option<PathBuf> {
    let items = items?;
    unsafe {
        if items.GetCount().ok()? == 0 {
            return None;
        }
        let item = items.GetItemAt(0).ok()?;
        let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = pwstr.to_string().ok()?;
        CoTaskMemFree(Some(pwstr.0 as *const _));
        Some(PathBuf::from(path))
    }
}

/// Allocate a CoTaskMem copy of a wide string for return to the shell.
fn copy_to_pwstr(src: PCWSTR) -> PWSTR {
    unsafe {
        let len = src.len(); // number of UTF-16 units, excluding NUL
        let bytes = (len + 1) * std::mem::size_of::<u16>();
        let dst = CoTaskMemAlloc(bytes) as *mut u16;
        if dst.is_null() {
            return PWSTR::null();
        }
        std::ptr::copy_nonoverlapping(src.0, dst, len);
        *dst.add(len) = 0;
        PWSTR(dst)
    }
}

/// Show a modal error message box (parity with the PS1's `throw`).
fn show_error(message: &str) {
    let wide: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(wide.as_ptr()),
            w!("Open in Devcontainer"),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(all(test, windows))]
mod win_tests {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

    /// Minimal unique temp dir; removed on drop.
    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn tmpdir() -> Tmp {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "odc-com-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }

    fn shell_array_for(path: &Path) -> IShellItemArray {
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let item: IShellItem =
                SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).unwrap();
            SHCreateShellItemArrayFromShellItem(&item).unwrap()
        }
    }

    fn state_for(path: &Path) -> u32 {
        let cmd: IExplorerCommand = DevcontainerCommand::open().into();
        let array = shell_array_for(path);
        unsafe { cmd.GetState(&array, BOOL(0)).unwrap() }
    }

    #[test]
    fn getstate_hidden_for_plain_folder() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let dir = tmpdir();
        assert_eq!(state_for(&dir.0), ECS_HIDDEN.0 as u32);
    }

    #[test]
    fn getstate_enabled_for_devcontainer_folder() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let dir = tmpdir();
        let dc = dir.0.join(".devcontainer");
        std::fs::create_dir(&dc).unwrap();
        std::fs::write(dc.join("devcontainer.json"), "{}").unwrap();
        assert_eq!(state_for(&dir.0), ECS_ENABLED.0 as u32);
    }
}
