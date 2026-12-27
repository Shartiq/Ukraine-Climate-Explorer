//! Desktop file selection and opening the exported file's directory.
use std::path::{Path, PathBuf};

#[cfg(windows)]
pub fn choose_csv(frame: &eframe::Frame, name: &str) -> Result<Option<PathBuf>, String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::{Win32::UI::Controls::Dialogs::*, w};

    let handle = frame.window_handle().map_err(|e| e.to_string())?;
    let RawWindowHandle::Win32(window) = handle.as_raw() else {
        return Err("Could not find the application window.".into());
    };
    let mut file = vec![0u16; 32768];
    for (slot, ch) in file.iter_mut().zip(name.encode_utf16()) {
        *slot = ch;
    }
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: window.hwnd.get() as _,
        lpstrTitle: w!("Export CSV"),
        lpstrFilter: w!("CSV (*.csv)\0*.csv\0"),
        nFilterIndex: 1,
        lpstrDefExt: w!("csv"),
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        Flags: OFN_EXPLORER
            | OFN_OVERWRITEPROMPT
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_HIDEREADONLY,
        ..Default::default()
    };
    // SAFETY: the frame owns the HWND and the writable buffer lives through this synchronous call.
    if unsafe { GetSaveFileNameW(&mut dialog) } == 0 {
        // SAFETY: read the calling thread's dialog error immediately after failure.
        return match unsafe { CommDlgExtendedError() } {
            0 => Ok(None),
            code => Err(format!("Could not open the Save As dialog (0x{code:X}).")),
        };
    }
    let end = file.iter().position(|&ch| ch == 0).unwrap_or(file.len());
    Ok(Some(OsString::from_wide(&file[..end]).into()))
}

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
pub fn choose_csv(_: &eframe::Frame, name: &str) -> Result<Option<PathBuf>, String> {
    let dir = crate::library::dir();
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
