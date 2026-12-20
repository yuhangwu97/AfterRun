//! Verify both pinned descriptors on each side of an archive exchange.
//! Inode, birth time, access time and change time can differ after copying.
use anyhow::{ensure, Result};
use std::{
    collections::BTreeMap,
    ffi::CStr,
    fs::File,
    mem::size_of_val,
    os::{macos::fs::MetadataExt as _, unix::fs::MetadataExt, unix::io::AsRawFd},
};

const UNSAFE: &str = "无法完整保留文件属性 · Cannot preserve file metadata";

// Request just the ACL reference. Darwin packs a length word followed by
// attrreference_t (offset, length). An absent ACL has zero payload. Refuse
// any ACL, including one inherited by the private copy.
fn no_acl(file: &File) -> Result<()> {
    let mut attrs = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: libc::ATTR_CMN_EXTENDED_SECURITY,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    let mut fields = [0u32; 3];
    // SAFETY: both buffers live for the call. REPORT_FULLSIZE detects a
    // truncated result even though we never read any variable-length data.
    let rc = unsafe {
        libc::fgetattrlist(
            file.as_raw_fd(),
            std::ptr::addr_of_mut!(attrs).cast(),
            fields.as_mut_ptr().cast(),
            size_of_val(&fields),
            libc::FSOPT_REPORT_FULLSIZE,
        )
    };
    ensure!(
        rc == 0 && fields[0] as usize == size_of_val(&fields) && fields[2] == 0,
        UNSAFE
    );
    Ok(())
}

// Bound both names and values. Attribute names and contents stay in memory
// for the comparison and never appear in diagnostics.
fn attributes(file: &File, compressed: bool) -> Result<BTreeMap<Vec<u8>, Vec<u8>>> {
    let fd = file.as_raw_fd();
    let flags = libc::XATTR_SHOWCOMPRESSION;
    let mut names = vec![0u8; 64 * 1024];
    // SAFETY: the descriptor remains open, and names is writable for len bytes.
    let count = unsafe { libc::flistxattr(fd, names.as_mut_ptr().cast(), names.len(), flags) };
    ensure!(count >= 0 && count as usize <= names.len(), UNSAFE);
    let mut values = BTreeMap::new();
    let mut remaining = 1024 * 1024usize;
    let mut header = None;
    let mut fork = false;
    for entry in names[..count as usize].split_inclusive(|&b| b == 0) {
        let name = CStr::from_bytes_with_nul(entry)?;
        match name.to_bytes() {
            b"com.apple.provenance" => continue,
            b"com.apple.ResourceFork" => {
                ensure!(compressed, UNSAFE);
                fork = true;
                continue;
            }
            _ => {}
        }
        // SAFETY: name is NUL-terminated. The null buffer requests the size.
        let size = unsafe { libc::fgetxattr(fd, name.as_ptr(), std::ptr::null_mut(), 0, 0, flags) };
        ensure!(size >= 0 && size as usize <= remaining, UNSAFE);
        remaining -= size as usize;
        if name.to_bytes() == b"com.apple.decmpfs" {
            ensure!(compressed, UNSAFE);
            header = Some(size);
            continue;
        }
        let mut value = vec![0u8; (size as usize).max(1)];
        // SAFETY: the buffer is writable for its full length. Reject changes
        // between the size query and read, including a formerly empty value.
        let read = unsafe {
            libc::fgetxattr(
                fd,
                name.as_ptr(),
                value.as_mut_ptr().cast(),
                value.len(),
                0,
                flags,
            )
        };
        ensure!(read == size, UNSAFE);
        value.truncate(size as usize);
        values.insert(name.to_bytes().to_vec(), value);
    }
    // A 16-byte decmpfs_disk_header contains no inline payload. Only that
    // representation needs a resource fork to hold the compressed data.
    ensure!(!fork || header == Some(16), UNSAFE);
    Ok(values)
}

pub(super) fn compatible(before: &File, after: &File) -> Result<()> {
    let a = before.metadata()?;
    let b = after.metadata()?;
    ensure!(
        a.is_file()
            && a.mode() == b.mode()
            && a.uid() == b.uid()
            && a.gid() == b.gid()
            && a.nlink() == 1
            && b.nlink() == 1
            && a.dev() == b.dev()
            && a.len() == b.len()
            && a.mtime() == b.mtime()
            && a.mtime_nsec() == b.mtime_nsec()
            && (a.st_flags() | b.st_flags()) & !libc::UF_COMPRESSED == 0,
        UNSAFE
    );
    no_acl(before)?;
    no_acl(after)?;
    ensure!(
        attributes(before, a.st_flags() == libc::UF_COMPRESSED)?
            == attributes(after, b.st_flags() == libc::UF_COMPRESSED)?,
        UNSAFE
    );
    Ok(())
}
