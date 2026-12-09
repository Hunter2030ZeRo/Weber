use anyhow::{Result, ensure};
use std::{
    fs::{DirBuilder, Metadata, OpenOptions},
    io::Read,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
};

pub(crate) fn backend_header(input: &mut impl Read) -> Result<[u8; 4]> {
    let mut header = [0; 4];
    input.read_exact(&mut header)?;
    ensure!(&header == b"\x7fELF", "Backend executable is not ELF");
    Ok(header)
}

pub(crate) fn read_regular_file(options: &mut OpenOptions) {
    options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
}

pub(crate) fn private_file(options: &mut OpenOptions) {
    options.mode(0o600);
}

pub(crate) fn private_directory(builder: &mut DirBuilder) {
    builder.mode(0o700);
}

pub(crate) fn is_redirect(metadata: &Metadata) -> bool {
    metadata.file_type().is_symlink()
}

pub(crate) fn is_generic_host(name: &std::ffi::OsStr) -> bool {
    name == "weber" || name == "weber-servo"
}

pub(crate) fn same_executable_name(name: &std::ffi::OsStr, entry: &str) -> bool {
    name == entry
}
