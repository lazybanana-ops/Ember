//! File references use Explorer's native file-drop clipboard format.
use std::{
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{GlobalFree, HWND},
    System::{DataExchange::*, Memory::*, Ole::CF_HDROP},
    UI::Shell::{DROPFILES, DragQueryFileW, HDROP},
};
pub fn paths(drop: HDROP) -> Vec<PathBuf> {
    let mut files = Vec::new();
    unsafe {
        let count = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
        for i in 0..count.min(crate::hub::LIMIT as u32) {
            let len = DragQueryFileW(drop, i, null_mut(), 0);
            if len == 0 || len > 4096 {
                continue;
            }
            let mut path = vec![0; len as usize + 1];
            if DragQueryFileW(drop, i, path.as_mut_ptr(), len + 1) == len {
                files.push(PathBuf::from(OsString::from_wide(&path[..len as usize])));
            }
        }
    }
    files
}
pub fn paste(hwnd: HWND) -> Option<Vec<PathBuf>> {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let data = GetClipboardData(CF_HDROP as u32);
        let result = (!data.is_null()).then(|| paths(data));
        CloseClipboard();
        result
    }
}
pub(super) fn file_drop(path: &Path) -> Option<HDROP> {
    let name: Vec<u16> = path.as_os_str().encode_wide().chain([0, 0]).collect();
    let offset = size_of::<DROPFILES>();
    unsafe {
        let data = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, offset + name.len() * 2);
        if data.is_null() {
            return None;
        }
        let ptr = GlobalLock(data).cast::<u8>();
        if ptr.is_null() {
            GlobalFree(data);
            return None;
        }
        ptr.cast::<DROPFILES>().write_unaligned(DROPFILES {
            pFiles: offset as u32,
            fWide: 1,
            ..Default::default()
        });
        std::ptr::copy_nonoverlapping(name.as_ptr(), ptr.add(offset).cast(), name.len());
        GlobalUnlock(data);
        Some(data)
    }
}
pub fn copy(hwnd: HWND, path: &Path) -> bool {
    let Some(data) = file_drop(path) else {
        return false;
    };
    unsafe {
        let mut sent = false;
        if OpenClipboard(hwnd) != 0 {
            sent = EmptyClipboard() != 0 && !SetClipboardData(CF_HDROP as u32, data).is_null();
            CloseClipboard();
        }
        if !sent {
            GlobalFree(data);
        }
        sent
    }
}

pub fn text(hwnd: HWND, text: &str) -> bool {
    let body: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        let data = GlobalAlloc(GMEM_MOVEABLE, body.len() * 2);
        if data.is_null() {
            return false;
        }
        let dest = GlobalLock(data);
        if dest.is_null() {
            GlobalFree(data);
            return false;
        }
        std::ptr::copy_nonoverlapping(body.as_ptr(), dest.cast(), body.len());
        GlobalUnlock(data);
        let mut ok = false;
        if OpenClipboard(hwnd) != 0 {
            ok = EmptyClipboard() != 0
                && !SetClipboardData(windows_sys::Win32::System::Ole::CF_UNICODETEXT as u32, data)
                    .is_null();
            CloseClipboard();
        }
        if !ok {
            GlobalFree(data);
        }
        ok
    }
}
