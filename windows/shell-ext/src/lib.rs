//! `open_devcontainer` — Windows Explorer shell extension that adds a
//! conditional "Open in Devcontainer" command.

mod devcontainer;

#[cfg(windows)]
mod com;

#[cfg(windows)]
mod dll {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::System::Com::*;

    use crate::com::{
        OpenDevcontainerCommand, OpenDevcontainerTerminalCommand, CLSID_OPEN_DEVCONTAINER,
        CLSID_OPEN_DEVCONTAINER_TERMINAL,
    };

    /// Outstanding object count; `DllCanUnloadNow` consults it.
    static LOCKS: AtomicUsize = AtomicUsize::new(0);

    #[implement(IClassFactory)]
    struct Factory {
        clsid: GUID,
    }

    impl IClassFactory_Impl for Factory_Impl {
        fn CreateInstance(
            &self,
            outer: Option<&IUnknown>,
            iid: *const GUID,
            object: *mut *mut core::ffi::c_void,
        ) -> Result<()> {
            if outer.is_some() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            let command: IExplorerCommand = if self.clsid == CLSID_OPEN_DEVCONTAINER_TERMINAL {
                OpenDevcontainerTerminalCommand.into()
            } else {
                OpenDevcontainerCommand.into()
            };
            unsafe { command.query(iid, object).ok() }
        }

        fn LockServer(&self, lock: BOOL) -> Result<()> {
            if lock.as_bool() {
                LOCKS.fetch_add(1, Ordering::SeqCst);
            } else {
                LOCKS.fetch_sub(1, Ordering::SeqCst);
            }
            Ok(())
        }
    }

    #[no_mangle]
    extern "system" fn DllGetClassObject(
        rclsid: *const GUID,
        riid: *const GUID,
        object: *mut *mut core::ffi::c_void,
    ) -> HRESULT {
        unsafe {
            if rclsid.is_null()
                || (*rclsid != CLSID_OPEN_DEVCONTAINER
                    && *rclsid != CLSID_OPEN_DEVCONTAINER_TERMINAL)
            {
                return CLASS_E_CLASSNOTAVAILABLE;
            }
            let factory: IClassFactory = Factory { clsid: *rclsid }.into();
            factory.query(riid, object)
        }
    }

    #[no_mangle]
    extern "system" fn DllCanUnloadNow() -> HRESULT {
        if LOCKS.load(Ordering::SeqCst) == 0 {
            S_OK
        } else {
            S_FALSE
        }
    }

    // Bring the interface type into scope for `CreateInstance`.
    use windows::Win32::UI::Shell::IExplorerCommand;
}
