//! L2 elevated NTFS fast path: `$MFT` enumeration via `FSCTL_ENUM_USN_DATA` and live incremental
//! tailing via `FSCTL_READ_USN_JOURNAL`. Returns `None` cleanly on `ERROR_ACCESS_DENIED` or non-NTFS
//! volumes so `os::windows` falls back seamlessly to L1 `FindFirstFileExW` + `ReadDirectoryChangesW`.

use super::windows::{filetime_to_unix_secs, from_wide_slice, to_wide_nul};
use crate::fsevents::{Event, HISTORY_DONE, KERNEL_DROPPED, MUST_SCAN_SUBDIRS};
use crate::walk::{FLAG_HIDDEN, KIND_DIR, KIND_FILE, KIND_LINK, Listing, NONE, RawEnt};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_HANDLE_EOF, ERROR_JOURNAL_ENTRY_DELETED, GENERIC_READ, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_ID_DESCRIPTOR, FILE_ID_DESCRIPTOR_0, FILE_NAME_NORMALIZED, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    FileIdType, GetFinalPathNameByHandleW, OPEN_EXISTING, OpenFileById, VOLUME_NAME_DOS,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{
    FSCTL_ENUM_USN_DATA, FSCTL_QUERY_USN_JOURNAL, FSCTL_READ_USN_JOURNAL, MFT_ENUM_DATA_V0, READ_USN_JOURNAL_DATA_V0,
    USN_JOURNAL_DATA_V0, USN_REASON_FILE_DELETE, USN_REASON_RENAME_NEW_NAME, USN_REASON_RENAME_OLD_NAME, USN_RECORD_V2,
};

const NTFS_ROOT_FRN: u64 = 0x0005_0000_0000_0005;

struct VolumeHandle(HANDLE);
impl Drop for VolumeHandle {
    fn drop(&mut self) {
        if self.0 != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(self.0) };
        }
    }
}

fn open_volume(drive: char) -> Option<VolumeHandle> {
    let path = to_wide_nul(&format!(r"\\.\{drive}:"));
    let h = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    (h != INVALID_HANDLE_VALUE).then_some(VolumeHandle(h))
}

fn query_journal(h: HANDLE) -> Option<USN_JOURNAL_DATA_V0> {
    let mut data: USN_JOURNAL_DATA_V0 = unsafe { std::mem::zeroed() };
    let mut bytes_ret = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            h,
            FSCTL_QUERY_USN_JOURNAL,
            std::ptr::null(),
            0,
            (&raw mut data).cast(),
            std::mem::size_of::<USN_JOURNAL_DATA_V0>() as u32,
            &mut bytes_ret,
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(data)
}

pub fn can_read_usn(drive: char) -> bool {
    open_volume(drive).and_then(|v| query_journal(v.0)).is_some()
}

pub fn current_usn(drive: char) -> Option<u64> {
    let v = open_volume(drive)?;
    let j = query_journal(v.0)?;
    Some(j.NextUsn.max(0) as u64)
}

#[derive(Clone)]
struct MftNode {
    parent_frn: u64,
    name: String,
    kind: u8,
    mtime: u32,
}

/// Enumerates all live entries on an NTFS volume via `FSCTL_ENUM_USN_DATA` and builds a
/// `Vec<Listing>` rooted at listing id 0 (the volume root, e.g. `C:`).
pub fn try_scan_ntfs_volume(drive: char) -> Option<Vec<Listing>> {
    let vol = open_volume(drive)?;
    let journal = query_journal(vol.0)?;

    let mut med = MFT_ENUM_DATA_V0 {
        StartFileReferenceNumber: 0,
        LowUsn: 0,
        HighUsn: journal.NextUsn,
    };
    let mut buf = vec![0u64; (256 * 1024) / 8];
    let mut nodes: HashMap<u64, MftNode> = HashMap::with_capacity(65_536);

    loop {
        let mut bytes_ret = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                vol.0,
                FSCTL_ENUM_USN_DATA,
                (&raw const med).cast(),
                std::mem::size_of::<MFT_ENUM_DATA_V0>() as u32,
                buf.as_mut_ptr().cast(),
                (buf.len() * 8) as u32,
                &mut bytes_ret,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
            if err == ERROR_HANDLE_EOF {
                break;
            }
            return None;
        }
        let n = bytes_ret as usize;
        if n <= 8 {
            break;
        }
        let raw = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), n) };
        med.StartFileReferenceNumber = u64::from_le_bytes(raw[..8].try_into().unwrap());
        let mut offset = 8usize;
        while offset + std::mem::size_of::<USN_RECORD_V2>() <= n {
            let rec = unsafe { &*(raw.as_ptr().add(offset).cast::<USN_RECORD_V2>()) };
            let rec_len = rec.RecordLength as usize;
            if rec_len == 0 || offset + rec_len > n {
                break;
            }
            if rec.MajorVersion == 2 {
                let name_off = offset + rec.FileNameOffset as usize;
                let name_len = rec.FileNameLength as usize;
                if name_off + name_len <= offset + rec_len {
                    let wide = unsafe {
                        std::slice::from_raw_parts(raw.as_ptr().add(name_off).cast::<u16>(), name_len / 2)
                    };
                    let name = from_wide_slice(wide);
                    if !name.is_empty() && name.len() <= u16::MAX as usize && name != "$Extend" {
                        let attrs = rec.FileAttributes;
                        let mut kind = if attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                            KIND_LINK
                        } else if attrs & FILE_ATTRIBUTE_DIRECTORY != 0 {
                            KIND_DIR
                        } else {
                            KIND_FILE
                        };
                        if attrs & FILE_ATTRIBUTE_HIDDEN != 0 {
                            kind |= FLAG_HIDDEN;
                        }
                        let ts = rec.TimeStamp as u64;
                        let mtime = filetime_to_unix_secs(ts as u32, (ts >> 32) as u32);
                        nodes.insert(
                            rec.FileReferenceNumber,
                            MftNode { parent_frn: rec.ParentFileReferenceNumber, name, kind, mtime },
                        );
                    }
                }
            }
            offset += rec_len;
        }
    }

    // Group children by parent FRN. Normalize high sequence bits only via exact lookup fallback.
    let root_frn = nodes
        .values()
        .find(|n| n.parent_frn & 0x0000_FFFF_FFFF_FFFF == 5)
        .map(|n| n.parent_frn)
        .unwrap_or(NTFS_ROOT_FRN);

    let mut children: HashMap<u64, Vec<u64>> = HashMap::new();
    for (&frn, node) in &nodes {
        children.entry(node.parent_frn).or_default().push(frn);
    }

    let mut listings = Vec::new();
    let mut visited = HashSet::new();
    let mut stack: Vec<(u64, u32)> = vec![(root_frn, 0)];
    let mut next_id = 1u32;
    visited.insert(root_frn);

    while let Some((dir_frn, listing_id)) = stack.pop() {
        let mut l = Listing { id: listing_id, names: Vec::new(), ents: Vec::new() };
        if let Some(kids) = children.get(&dir_frn) {
            for &kid_frn in kids {
                let Some(node) = nodes.get(&kid_frn) else { continue };
                let lower = node.name.to_ascii_lowercase();
                if lower == "system volume information" || lower == "$extend" {
                    continue;
                }
                let child = if node.kind & 3 == KIND_DIR && visited.insert(kid_frn) {
                    let cid = next_id;
                    next_id += 1;
                    stack.push((kid_frn, cid));
                    cid
                } else {
                    NONE
                };
                let nb = node.name.as_bytes();
                l.ents.push(RawEnt {
                    name_off: l.names.len() as u32,
                    name_len: nb.len() as u16,
                    kind: node.kind,
                    size: 0,
                    mtime: node.mtime,
                    child,
                });
                l.names.extend_from_slice(nb);
            }
        }
        listings.push(l);
    }

    Some(listings)
}

/// Follows an NTFS volume's USN Change Journal incrementally, emitting directory-level events.
pub fn watch_usn_volume(
    drive: char,
    since_usn: u64,
    tx: Sender<Vec<Event>>,
    stream: u32,
    ours: Vec<u8>,
    stop: Arc<AtomicBool>,
) {
    let Some(vol) = open_volume(drive) else { return };
    let Some(journal) = query_journal(vol.0) else { return };
    let mut start_usn = if since_usn > 0 && (since_usn as i64) >= journal.FirstUsn && (since_usn as i64) <= journal.NextUsn {
        since_usn as i64
    } else {
        if since_usn > 0 {
            let _ = tx.send(vec![Event {
                path: b"/".to_vec(),
                flags: KERNEL_DROPPED | MUST_SCAN_SUBDIRS,
                id: journal.NextUsn.max(0) as u64,
                stream,
            }]);
        }
        journal.NextUsn
    };

    let _ = tx.send(vec![Event {
        path: b"/".to_vec(),
        flags: HISTORY_DONE,
        id: start_usn.max(0) as u64,
        stream,
    }]);

    // Lightweight parent FRN -> internal path cache resolved lazily from current directory table.
    let mut dir_cache: HashMap<u64, Vec<u8>> = HashMap::new();
    let drive_root = format!("/{drive}:").into_bytes();
    let mut buf = vec![0u64; (64 * 1024) / 8];

    while !stop.load(Ordering::Relaxed) {
        let input = READ_USN_JOURNAL_DATA_V0 {
            StartUsn: start_usn,
            ReasonMask: 0xFFFF_FFFF,
            ReturnOnlyOnClose: 0,
            Timeout: 0,
            BytesToWaitFor: 0,
            UsnJournalID: journal.UsnJournalID,
        };
        let mut bytes_ret = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                vol.0,
                FSCTL_READ_USN_JOURNAL,
                (&raw const input).cast(),
                std::mem::size_of::<READ_USN_JOURNAL_DATA_V0>() as u32,
                buf.as_mut_ptr().cast(),
                (buf.len() * 8) as u32,
                &mut bytes_ret,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
            if err == ERROR_JOURNAL_ENTRY_DELETED {
                let _ = tx.send(vec![Event {
                    path: b"/".to_vec(),
                    flags: KERNEL_DROPPED | MUST_SCAN_SUBDIRS,
                    id: journal.NextUsn.max(0) as u64,
                    stream,
                }]);
                if let Some(fresh) = query_journal(vol.0) {
                    start_usn = fresh.NextUsn;
                }
            }
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        let n = bytes_ret as usize;
        if n <= 8 {
            std::thread::sleep(Duration::from_millis(120));
            continue;
        }
        let raw = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), n) };
        let next_usn = i64::from_le_bytes(raw[..8].try_into().unwrap());
        let mut offset = 8usize;
        let mut dirty_dirs: HashMap<Vec<u8>, (u32, u64)> = HashMap::new();
        while offset + std::mem::size_of::<USN_RECORD_V2>() <= n {
            let rec = unsafe { &*(raw.as_ptr().add(offset).cast::<USN_RECORD_V2>()) };
            let rec_len = rec.RecordLength as usize;
            if rec_len == 0 || offset + rec_len > n {
                break;
            }
            if rec.MajorVersion == 2 {
                let pfrn = rec.ParentFileReferenceNumber;
                let dir_mutated = (rec.FileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0
                    && (rec.Reason & (USN_REASON_RENAME_OLD_NAME | USN_REASON_RENAME_NEW_NAME | USN_REASON_FILE_DELETE)) != 0;
                if dir_mutated {
                    if let Some(old) = dir_cache.remove(&rec.FileReferenceNumber) {
                        let mut prefix = Vec::with_capacity(old.len() + 1);
                        prefix.extend_from_slice(&old);
                        prefix.push(b'/');
                        dir_cache.retain(|_, v| !v.starts_with(&prefix));
                    }
                }
                if let Some(dir_path) = resolve_parent_dir(vol.0, pfrn, &drive_root, &mut dir_cache) {
                    if crate::engine::under(&dir_path, &ours) || !crate::walk::blocked(&dir_path) {
                        let flags = if dir_mutated { MUST_SCAN_SUBDIRS } else { 0 };
                        let usn = rec.Usn.max(0) as u64;
                        dirty_dirs
                            .entry(dir_path)
                            .and_modify(|(f, id)| {
                                *f |= flags;
                                *id = (*id).min(usn);
                            })
                            .or_insert((flags, usn));
                    }
                }
            }
            offset += rec_len;
        }
        start_usn = next_usn;
        if !dirty_dirs.is_empty() {
            let batch: Vec<Event> = dirty_dirs
                .into_iter()
                .map(|(path, (flags, id))| Event { path, flags, id, stream })
                .collect();
            if tx.send(batch).is_err() {
                break;
            }
        } else {
            std::thread::sleep(Duration::from_millis(80));
        }
    }
}

fn resolve_frn_path(vol: HANDLE, frn: u64) -> Option<Vec<u8>> {
    let desc = FILE_ID_DESCRIPTOR {
        dwSize: std::mem::size_of::<FILE_ID_DESCRIPTOR>() as u32,
        Type: FileIdType,
        Anonymous: FILE_ID_DESCRIPTOR_0 { FileId: frn as i64 },
    };
    let h = unsafe {
        OpenFileById(
            vol,
            &desc,
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            FILE_FLAG_BACKUP_SEMANTICS,
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return None;
    }
    let handle = VolumeHandle(h);
    let mut buf = vec![0u16; 512];
    let mut len = unsafe {
        GetFinalPathNameByHandleW(handle.0, buf.as_mut_ptr(), buf.len() as u32, FILE_NAME_NORMALIZED | VOLUME_NAME_DOS)
    };
    if len as usize >= buf.len() {
        buf.resize(len as usize + 1, 0);
        len = unsafe {
            GetFinalPathNameByHandleW(handle.0, buf.as_mut_ptr(), buf.len() as u32, FILE_NAME_NORMALIZED | VOLUME_NAME_DOS)
        };
    }
    if len == 0 || len as usize >= buf.len() {
        return None;
    }
    let wide_str = from_wide_slice(&buf[..len as usize]);
    let internal = crate::os::win_to_internal(&wide_str);
    (!internal.is_empty()).then_some(internal)
}

fn resolve_parent_dir(vol: HANDLE, parent_frn: u64, drive_root: &[u8], cache: &mut HashMap<u64, Vec<u8>>) -> Option<Vec<u8>> {
    if parent_frn & 0x0000_FFFF_FFFF_FFFF == 5 {
        return Some(drive_root.to_vec());
    }
    if let Some(cached) = cache.get(&parent_frn) {
        return Some(cached.clone());
    }
    let path = resolve_frn_path(vol, parent_frn)?;
    if cache.len() > 50_000 {
        cache.clear();
    }
    cache.insert(parent_frn, path.clone());
    Some(path)
}
