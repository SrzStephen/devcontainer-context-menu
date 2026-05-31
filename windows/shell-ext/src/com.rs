//! Windows COM plumbing: an `IExplorerCommand` whose visibility depends on
//! whether the clicked folder has a devcontainer config.

use std::path::PathBuf;

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

use crate::devcontainer;

/// Fixed CLSID for this shell extension. See plan pre-flight.
pub const CLSID_OPEN_DEVCONTAINER: GUID = GUID::from_u128(0x7b9e4c2a_1f3d_4e5a_8c6b_9d0e1f2a3b4c);

const MENU_TITLE: PCWSTR = w!("Open in Devcontainer");

/// The `IExplorerCommand` implementation.
#[implement(IExplorerCommand)]
pub struct OpenDevcontainerCommand;

impl IExplorerCommand_Impl for OpenDevcontainerCommand_Impl {
    fn GetTitle(&self, _items: Option<&IShellItemArray>) -> Result<PWSTR> {
        // Return a heap copy; Explorer frees it with CoTaskMemFree.
        Ok(copy_to_pwstr(MENU_TITLE))
    }

    fn GetIcon(&self, _items: Option<&IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetToolTip(&self, _items: Option<&IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetCanonicalName(&self) -> Result<GUID> {
        Ok(CLSID_OPEN_DEVCONTAINER)
    }

    fn GetState(&self, items: Option<&IShellItemArray>, _slow: BOOL) -> Result<u32> {
        match clicked_folder(items) {
            Some(path) if devcontainer::has_config(&path) => Ok(ECS_ENABLED.0 as u32),
            _ => Ok(ECS_HIDDEN.0 as u32),
        }
    }

    fn Invoke(&self, items: Option<&IShellItemArray>, _ctx: Option<&IBindCtx>) -> Result<()> {
        if let Some(path) = clicked_folder(items) {
            if let Err(message) = devcontainer::open_in_devcontainer(&path) {
                show_error(&message);
            }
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
