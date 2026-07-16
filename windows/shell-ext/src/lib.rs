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
        DevcontainerCommand, CLSID_OPEN_DEVCONTAINER, CLSID_OPEN_DEVCONTAINER_TERMINAL,
    };

    /// `LockServer` lock count; `DllCanUnloadNow` consults it. This does NOT
    /// track outstanding objects — a live `IExplorerCommand` does not keep
    /// the DLL loaded, only an explicit `LockServer(TRUE)`/`LockServer(FALSE)`
    /// pair does.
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
                DevcontainerCommand::terminal().into()
            } else {
                DevcontainerCommand::open().into()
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

    #[cfg(all(test, windows))]
    mod tests {
        use super::*;
        use core::ffi::c_void;
        use core::ptr::null_mut;
        use std::sync::Mutex;
        use windows::core::Interface;

        /// Serializes tests that touch the process-global `LOCKS` counter.
        ///
        /// `LOCKS` is a process-global `AtomicUsize` and `cargo test` runs tests
        /// on parallel threads, so any future test calling `LockServer` MUST
        /// take this lock, or it may race with `can_unload_tracks_lock_server`.
        static LOCKS_GUARD: Mutex<()> = Mutex::new(());

        /// Restores LOCKS on drop so a failed assertion cannot leave the count
        /// elevated for the rest of this test binary.
        struct LockReset(usize);
        impl Drop for LockReset {
            fn drop(&mut self) {
                LOCKS.store(self.0, Ordering::SeqCst);
            }
        }

        /// Obtain the class factory for a CLSID via the raw export.
        fn factory_for(clsid: &GUID) -> IClassFactory {
            let mut obj: *mut c_void = null_mut();
            let hr = DllGetClassObject(clsid, &IClassFactory::IID, &mut obj);
            assert!(hr.is_ok(), "DllGetClassObject failed: {hr:?}");
            unsafe { IClassFactory::from_raw(obj) }
        }

        /// The command title produced by a CLSID's factory.
        fn title_for(clsid: &GUID) -> String {
            let factory = factory_for(clsid);
            let cmd: IExplorerCommand = unsafe { factory.CreateInstance(None).unwrap() };
            let pw = unsafe { cmd.GetTitle(None).unwrap() };
            unsafe { pw.to_string().unwrap() }
        }

        #[test]
        fn dispatch_open_clsid_yields_open_title() {
            assert_eq!(title_for(&CLSID_OPEN_DEVCONTAINER), "Open in Devcontainer");
        }

        #[test]
        fn dispatch_terminal_clsid_yields_terminal_title() {
            assert_eq!(
                title_for(&CLSID_OPEN_DEVCONTAINER_TERMINAL),
                "Open in Devcontainer Terminal"
            );
        }

        #[test]
        fn unknown_clsid_is_class_not_available() {
            let other = GUID::from_u128(0x00000000_0000_0000_0000_000000000001);
            let mut obj: *mut c_void = null_mut();
            let hr = DllGetClassObject(&other, &IClassFactory::IID, &mut obj);
            assert_eq!(hr, CLASS_E_CLASSNOTAVAILABLE);
        }

        #[test]
        fn can_unload_tracks_lock_server() {
            let _guard = LOCKS_GUARD.lock().unwrap();
            let _reset = LockReset(LOCKS.load(Ordering::SeqCst));

            assert_eq!(DllCanUnloadNow(), S_OK);
            let factory = factory_for(&CLSID_OPEN_DEVCONTAINER);
            unsafe { factory.LockServer(BOOL(1)).unwrap() };
            assert_eq!(DllCanUnloadNow(), S_FALSE);
            unsafe { factory.LockServer(BOOL(0)).unwrap() };
            assert_eq!(DllCanUnloadNow(), S_OK);
        }
    }
}
