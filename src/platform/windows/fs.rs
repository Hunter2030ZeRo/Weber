use anyhow::{Result, ensure};
use std::{
    ffi::OsStr,
    fs::{DirBuilder, Metadata, OpenOptions},
    io::{Read, Seek, SeekFrom},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
};

pub(crate) fn backend_header(input: &mut (impl Read + Seek)) -> Result<[u8; 4]> {
    let mut signature = [0; 4];
    input.read_exact(&mut signature)?;
    ensure!(
        signature.starts_with(b"MZ"),
        "Backend executable is not a PE image"
    );
    let mut offset = [0; 4];
    input.seek(SeekFrom::Start(0x3c))?;
    input.read_exact(&mut offset)?;
    let offset = u32::from_le_bytes(offset);
    ensure!(offset >= 0x40, "Invalid PE header offset");
    input.seek(SeekFrom::Start(u64::from(offset)))?;
    let mut pe = [0; 4];
    input.read_exact(&mut pe)?;
    ensure!(&pe == b"PE\0\0", "Invalid PE signature");
    input.seek(SeekFrom::Start(4))?;
    Ok(signature)
}

pub(crate) fn read_regular_file(options: &mut OpenOptions) {
    options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
}

pub(crate) fn is_redirect(metadata: &Metadata) -> bool {
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

// The Windows application directories inherit the user's profile ACL.
pub(crate) fn private_file(_options: &mut OpenOptions) {}
pub(crate) fn private_directory(_builder: &mut DirBuilder) {}

pub(crate) fn is_generic_host(name: &OsStr) -> bool {
    same_executable_name(name, "weber.exe") || same_executable_name(name, "weber-servo.exe")
}

pub(crate) fn same_executable_name(name: &OsStr, entry: &str) -> bool {
    name.to_str()
        .is_some_and(|name| name.eq_ignore_ascii_case(entry))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn validates_pe_without_consuming_hash_input() -> Result<()> {
        let mut bytes = [0; 96];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[0x3c..0x40].copy_from_slice(&0x40u32.to_le_bytes());
        bytes[0x40..0x44].copy_from_slice(b"PE\0\0");
        let mut input = Cursor::new(bytes);
        assert_eq!(backend_header(&mut input)?, *b"MZ\0\0");
        assert_eq!(input.position(), 4);
        bytes[0x40] = 0;
        assert!(backend_header(&mut Cursor::new(bytes)).is_err());
        assert!(backend_header(&mut Cursor::new(*b"MZ")).is_err());
        Ok(())
    }

    #[test]
    fn packaged_executable_matching_uses_windows_case_rules() {
        assert!(is_generic_host(OsStr::new("Weber.EXE")));
        assert!(same_executable_name(OsStr::new("Vulcan.EXE"), "vulcan.exe"));
        assert!(!same_executable_name(OsStr::new("Vulcan.exe"), "other.exe"));
    }
}
