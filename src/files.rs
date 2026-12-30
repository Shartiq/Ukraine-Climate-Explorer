//! Desktop file selection and opening the exported file's directory.
use std::path::{Path, PathBuf};

#[cfg(windows)]
mod native {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows::{
        Win32::{
            Foundation::{ERROR_CANCELLED, HWND},
            System::Com::*,
            UI::Shell::{Common::COMDLG_FILTERSPEC, *},
        },
        core::{HRESULT, HSTRING, w},
    };

    #[derive(Clone, Copy)]
    enum Picker {
        Folder,
        Csv,
        SaveBackup,
        OpenBackup,
        Screenshot,
    }

    impl Picker {
        fn title(self) -> &'static str {
            crate::tr(match self {
                Self::Folder => "Export folder",
                Self::Csv => "Export CSV",
                Self::SaveBackup => "Create backup",
                Self::OpenBackup => "Restore backup",
                Self::Screenshot => "Choose screenshot",
            })
        }
        fn saving(self) -> bool {
            matches!(self, Self::Csv | Self::SaveBackup)
        }
        fn create(self, dir: Option<&Path>, name: &str) -> windows::core::Result<IFileDialog> {
            let class = if self.saving() {
                &FileSaveDialog
            } else {
                &FileOpenDialog
            };
            // SAFETY: the caller holds a COM apartment on this thread. Shell copies
            // the strings passed to its setters and owns references to its items.
            unsafe {
                let dialog: IFileDialog = CoCreateInstance(class, None, CLSCTX_INPROC_SERVER)?;
                let mut flags = dialog.GetOptions()?
                    | FOS_FORCEFILESYSTEM
                    | FOS_NOCHANGEDIR
                    | FOS_PATHMUSTEXIST;
                flags |= match self {
                    Self::Folder => FOS_PICKFOLDERS,
                    Self::OpenBackup | Self::Screenshot => FOS_FILEMUSTEXIST,
                    Self::Csv | Self::SaveBackup => FOS_OVERWRITEPROMPT | FOS_STRICTFILETYPES,
                };
                dialog.SetOptions(flags)?;
                dialog.SetTitle(&HSTRING::from(self.title()))?;
                if !matches!(self, Self::Folder) {
                    let (label, pattern, ext) = match self {
                        Self::Screenshot => (w!("PNG (*.png)"), w!("*.png"), w!("png")),
                        Self::Csv => (w!("CSV (*.csv)"), w!("*.csv"), w!("csv")),
                        _ => (
                            w!("UCE Atlas (*.ucebackup)"),
                            w!("*.ucebackup"),
                            w!("ucebackup"),
                        ),
                    };
                    dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                        pszName: label,
                        pszSpec: pattern,
                    }])?;
                    dialog.SetFileTypeIndex(1)?;
                    dialog.SetDefaultExtension(ext)?;
                }
                if self.saving() {
                    dialog.SetFileName(&HSTRING::from(name))?;
                }
                // Browse must also work when the configured folder has been moved.
                if let Some(existing) = dir.and_then(|d| d.ancestors().find(|p| p.is_dir())) {
                    let item: IShellItem =
                        SHCreateItemFromParsingName(&HSTRING::from(existing.as_os_str()), None)?;
                    dialog.SetFolder(&item)?;
                }
                Ok(dialog)
            }
        }
        fn pick(
            self,
            owner: HWND,
            dir: Option<&Path>,
            name: &str,
        ) -> windows::core::Result<Option<PathBuf>> {
            let _apartment = Apartment::enter()?;
            let dialog = self.create(dir, name)?;
            // SAFETY: Show is modal and the owning frame lives until it returns.
            // SIGDN_FILESYSPATH returns a null-terminated, task-allocated string.
            unsafe {
                if let Err(e) = dialog.Show(owner) {
                    if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                        return Ok(None);
                    }
                    return Err(e);
                }
                let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let result = PathBuf::from(OsString::from_wide(path.as_wide()));
                CoTaskMemFree(Some(path.0.cast()));
                Ok(Some(result))
            }
        }
        fn show(
            self,
            frame: &eframe::Frame,
            dir: Option<&Path>,
            name: &str,
        ) -> Result<Option<PathBuf>, String> {
            let RawWindowHandle::Win32(window) =
                frame.window_handle().map_err(|e| e.to_string())?.as_raw()
            else {
                return Err("Could not find the application window.".into());
            };
            self.pick(HWND(window.hwnd.get() as _), dir, name)
                .map_err(|e| {
                    format!(
                        "{} (0x{:08X})",
                        crate::tr("Could not open the file dialog."),
                        e.code().0
                    )
                })
        }
    }
    struct Apartment;
    impl Apartment {
        fn enter() -> windows::core::Result<Self> {
            // Both S_OK and S_FALSE require a matching CoUninitialize.
            unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()?;
            }
            Ok(Self)
        }
    }
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }

    pub fn screenshot_dialog(frame: &eframe::Frame) -> Result<Option<PathBuf>, String> {
        Picker::Screenshot.show(frame, None, "")
    }
    pub fn folder_dialog(frame: &eframe::Frame, dir: &Path) -> Result<Option<PathBuf>, String> {
        Picker::Folder.show(frame, Some(dir), "")
    }
    pub fn choose_csv(
        frame: &eframe::Frame,
        name: &str,
        dir: &Path,
    ) -> Result<Option<PathBuf>, String> {
        let initial = match std::fs::create_dir_all(dir) {
            Ok(()) => Some(dir),
            Err(e) => {
                crate::failure::log("CSV folder", e.kind());
                None
            }
        };
        Picker::Csv.show(frame, initial, name)
    }
    pub fn backup_dialog(frame: &eframe::Frame, open: bool) -> Result<Option<PathBuf>, String> {
        if open {
            Picker::OpenBackup.show(frame, None, "")
        } else {
            let name = format!(
                "UCE-{}.ucebackup",
                chrono::Local::now().format("%Y-%m-%d-%H%M%S")
            );
            Picker::SaveBackup.show(frame, None, &name)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn native_picker_options() {
            let _guard = Apartment::enter().unwrap();
            for kind in [
                Picker::Folder,
                Picker::Csv,
                Picker::SaveBackup,
                Picker::Screenshot,
                Picker::OpenBackup,
            ] {
                let dialog = kind.create(None, "sample").unwrap();
                let flags = unsafe { dialog.GetOptions().unwrap() };
                assert!(flags.contains(FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR));
                assert_eq!(
                    flags.contains(FOS_PICKFOLDERS),
                    matches!(kind, Picker::Folder)
                );
                if kind.saving() {
                    assert!(flags.contains(FOS_OVERWRITEPROMPT | FOS_STRICTFILETYPES));
                }
                if matches!(kind, Picker::OpenBackup | Picker::Screenshot) {
                    assert!(flags.contains(FOS_FILEMUSTEXIST));
                }
            }
        }

        // Run explicitly on a desktop. The timer only cancels our own dialog.
        #[test]
        #[ignore = "opens native shell windows"]
        fn show_and_cancel_all_pickers() {
            use std::{cell::RefCell, ptr::null_mut};
            use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
            thread_local! {
                static ACTIVE:RefCell<Option<IFileDialog>>=const{RefCell::new(None)};
                static FOLDER:RefCell<Option<PathBuf>>=const{RefCell::new(None)};
            }
            unsafe extern "system" fn close(_: *mut std::ffi::c_void, _: u32, _: usize, _: u32) {
                ACTIVE.with_borrow(|active| {
                    if let Some(d) = active {
                        unsafe {
                            if let Ok(path) = d
                                .GetFolder()
                                .and_then(|item| item.GetDisplayName(SIGDN_FILESYSPATH))
                            {
                                FOLDER
                                    .set(Some(PathBuf::from(OsString::from_wide(path.as_wide()))));
                                CoTaskMemFree(Some(path.0.cast()));
                            }
                            let _ = d.Close(HRESULT::from_win32(ERROR_CANCELLED.0));
                        }
                    }
                });
            }
            let root = std::env::temp_dir().join(format!("UCE-Київ-{}", std::process::id()));
            std::fs::create_dir(&root).unwrap();
            let _guard = Apartment::enter().unwrap();
            for (kind, dir, name) in [
                (Picker::Folder, Some(root.join("missing")), ""),
                (Picker::Csv, Some(root.clone()), "Київ.csv"),
                (Picker::SaveBackup, None, "test.ucebackup"),
                (Picker::Screenshot, None, ""),
                (Picker::OpenBackup, None, ""),
            ] {
                println!("Preparing {}", kind.title());
                FOLDER.set(None);
                let dialog = kind.create(dir.as_deref(), name).unwrap();
                println!("Showing {}", kind.title());
                ACTIVE.set(Some(dialog.clone()));
                unsafe {
                    let timer = SetTimer(null_mut(), 0, 850, Some(close));
                    assert_ne!(timer, 0);
                    let result = dialog.Show(HWND::default());
                    KillTimer(null_mut(), timer);
                    ACTIVE.set(None);
                    assert_eq!(
                        result.unwrap_err().code(),
                        HRESULT::from_win32(ERROR_CANCELLED.0)
                    );
                }
                if dir.is_some() {
                    assert_eq!(
                        FOLDER.take().unwrap().canonicalize().unwrap(),
                        root.canonicalize().unwrap()
                    );
                }
                println!("{} cancelled", kind.title());
            }
            std::fs::remove_dir(root).unwrap();
        }
    }
}
#[cfg(windows)]
pub use native::{backup_dialog, choose_csv, folder_dialog, screenshot_dialog};

#[cfg(windows)]
pub fn open_folder(folder: &Path) -> bool {
    use std::{
        os::windows::ffi::OsStrExt,
        ptr::{null, null_mut},
    };
    use windows_sys::{
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        w,
    };
    if !folder.is_dir() {
        return false;
    }
    let path: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: pass the existing folder as one NUL-terminated path, without shell arguments.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            w!("open"),
            path.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32
}

#[cfg(not(windows))]
pub fn choose_csv(_: &eframe::Frame, name: &str, dir: &Path) -> Result<Option<PathBuf>, String> {
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(Some(dir.join(name)))
}

#[cfg(not(windows))]
pub fn open_folder(folder: &Path) -> bool {
    let tool = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(tool).arg(folder).spawn().is_ok()
}

#[cfg(windows)]
pub fn documents() -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr::null_mut};
    use windows_sys::Win32::UI::Shell::*;
    let mut buf = [0u16; 260];
    // SHGetFolderPathW writes at most MAX_PATH characters, including NUL.
    if unsafe {
        SHGetFolderPathW(
            null_mut(),
            CSIDL_PERSONAL as i32,
            null_mut(),
            0,
            buf.as_mut_ptr(),
        )
    } < 0
    {
        return None;
    }
    Some(OsString::from_wide(&buf[..buf.iter().position(|c| *c == 0)?]).into())
}
#[cfg(not(windows))]
pub fn documents() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|s| PathBuf::from(s).join("Documents"))
}
#[cfg(not(windows))]
pub fn folder_dialog(_: &eframe::Frame, _: &Path) -> Result<Option<PathBuf>, String> {
    Err("Requires Windows".into())
}
#[cfg(not(windows))]
pub fn backup_dialog(_: &eframe::Frame, _: bool) -> Result<Option<PathBuf>, String> {
    Err("Requires Windows".into())
}
