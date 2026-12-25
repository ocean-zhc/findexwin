//! Copying a result as a file (Ctrl+C), to paste in a file manager, a mail or a chat: the system's file list on Windows
//! (CF_HDROP, as Explorer's own Copy), GNOME's and the freedesktop file targets on Linux (Files, Dolphin and the rest take
//! one of them), with the path as text besides.

use std::path::Path;

#[cfg(windows)]
pub fn copy_file(window: &tauri::WebviewWindow, path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{GlobalFree, POINT};
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows_sys::Win32::UI::Shell::DROPFILES;
    const CF_HDROP: u32 = 15;
    // DROPFILES, then the paths, each ending in a NUL and the list in another; written as Windows writes them (the helper
    // reports "D:/…").
    let native = std::path::PathBuf::from(path.to_string_lossy().replace('/', "\\"));
    let names: Vec<u16> = native.as_os_str().encode_wide().chain([0, 0]).collect();
    let header = std::mem::size_of::<DROPFILES>();
    let owner = window.hwnd().map_err(|error| error.to_string())?.0 as _;
    // SAFETY: the memory is allocated for the header and the names and written within that; once the clipboard has it,
    // it's the clipboard's (freed here only when it didn't take it).
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, header + names.len() * 2);
        if memory.is_null() {
            return Err("no memory for the clipboard".into());
        }
        let start = GlobalLock(memory) as *mut u8;
        start.cast::<DROPFILES>().write(DROPFILES { pFiles: header as u32, pt: POINT { x: 0, y: 0 }, fNC: 0, fWide: 1 });
        std::ptr::copy_nonoverlapping(names.as_ptr().cast::<u8>(), start.add(header), names.len() * 2);
        GlobalUnlock(memory);
        // The window owns the clipboard: without an owner, Windows won't take the data.
        if OpenClipboard(owner) == 0 {
            GlobalFree(memory);
            return Err("the clipboard is busy".into());
        }
        EmptyClipboard();
        let taken = !SetClipboardData(CF_HDROP, memory).is_null();
        CloseClipboard();
        if !taken {
            GlobalFree(memory);
            return Err("the clipboard didn't take the file".into());
        }
    }
    Ok(())
}

/// GTK's clipboard, from the main thread; it answers whoever pastes for as long as Findex runs (it lives in the tray).
#[cfg(target_os = "linux")]
pub fn copy_file(window: &tauri::WebviewWindow, path: &Path) -> Result<(), String> {
    use gtk::prelude::*;
    let uri = gio::File::for_path(path).uri().to_string();
    let text = path.display().to_string();
    window
        .run_on_main_thread(move || {
            let targets = [
                gtk::TargetEntry::new("x-special/gnome-copied-files", gtk::TargetFlags::empty(), 0),
                gtk::TargetEntry::new("text/uri-list", gtk::TargetFlags::empty(), 1),
                gtk::TargetEntry::new("UTF8_STRING", gtk::TargetFlags::empty(), 2),
                gtk::TargetEntry::new("text/plain;charset=utf-8", gtk::TargetFlags::empty(), 2),
            ];
            let clipboard = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
            clipboard.set_with_data(&targets, move |_, selection, info| match info {
                0 => selection.set(&selection.target(), 8, format!("copy\n{uri}").as_bytes()),
                1 => selection.set(&selection.target(), 8, format!("{uri}\r\n").as_bytes()),
                _ => {
                    selection.set_text(&text);
                }
            });
        })
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
pub fn copy_file(window: &tauri::WebviewWindow, path: &Path) -> Result<(), String> {
    use objc2::runtime::ProtocolObject;
    use objc2_app_kit::{NSPasteboard, NSPasteboardWriting};
    use objc2_foundation::{NSArray, NSString, NSURL};

    let raw = path.display().to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    window
        .run_on_main_thread(move || {
            let ns_path = NSString::from_str(&raw);
            let url = NSURL::fileURLWithPath(&ns_path);
            let item: &ProtocolObject<dyn NSPasteboardWriting> = ProtocolObject::from_ref(&*url);
            let objects = NSArray::from_slice(&[item]);
            let pb = NSPasteboard::generalPasteboard();
            pb.clearContents();
            let ok = pb.writeObjects(&objects);
            let _ = tx.send(if ok {
                Ok(())
            } else {
                Err("NSPasteboard rejected the file URL".to_string())
            });
        })
        .map_err(|error| error.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}

#[cfg(target_os = "macos")]
pub fn copy_text(window: &tauri::WebviewWindow, text: &str) -> Result<(), String> {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    use objc2_foundation::NSString;

    let owned = text.to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    window
        .run_on_main_thread(move || {
            let pb = NSPasteboard::generalPasteboard();
            pb.clearContents();
            let s = NSString::from_str(&owned);
            // SAFETY: NSPasteboardTypeString is an immutable AppKit static constant valid for the process lifetime.
            let ok = unsafe { pb.setString_forType(&s, NSPasteboardTypeString) };
            let _ = tx.send(if ok {
                Ok(())
            } else {
                Err("NSPasteboard rejected the text".to_string())
            });
        })
        .map_err(|error| error.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn copy_file(_: &tauri::WebviewWindow, _: &Path) -> Result<(), String> {
    Err("copy_file is unsupported on this platform".into())
}

#[cfg(not(target_os = "macos"))]
pub fn copy_text(_: &tauri::WebviewWindow, _: &str) -> Result<(), String> {
    Err("copy_text falls back to browser clipboard outside macOS".into())
}
