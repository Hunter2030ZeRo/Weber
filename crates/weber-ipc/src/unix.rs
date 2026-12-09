use crate::Transport;
use bytes::Bytes;
use memmap2::MmapOptions;
use rustix::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use rustix::io::{FdFlags, fcntl_setfd};
use rustix::net::{
    RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, ReturnFlags, SendAncillaryBuffer,
    SendAncillaryMessage, SendFlags, recvmsg, sendmsg,
};
use std::fs::File;
use std::io::{self, IoSlice, IoSliceMut, Write};
use std::mem::MaybeUninit;
use std::os::unix::{net::UnixDatagram, process::CommandExt};
use std::process::{Child, Command};

const CHANNEL: &str = "WEBER_BULK_SOCKET";

pub struct Setup(Option<(UnixDatagram, UnixDatagram)>);

impl Setup {
    pub fn prepare(command: &mut Command) -> Self {
        command.env_remove(CHANNEL);
        let mut setup = || -> io::Result<_> {
            let (host, backend) = UnixDatagram::pair()?;
            host.set_nonblocking(true)?;
            backend.set_nonblocking(true)?;
            let fd = backend.as_raw_fd();
            command.env(CHANNEL, fd.to_string());
            // SAFETY: The raw descriptor belongs to backend and stays live
            // until the parent spawns this command. The forked child calls
            // only async-signal-safe fcntl before exec.
            unsafe {
                command.pre_exec(move || {
                    if libc::fcntl(fd, libc::F_SETFD, 0) < 0 {
                        return Err(io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
            Ok((host, backend))
        };
        Self(setup().ok())
    }

    pub fn connect(self, _: &Child) -> Receiver {
        Receiver(self.0.map(|(host, _)| host))
    }
}

pub struct Publisher(Option<OwnedFd>);

impl Publisher {
    pub fn connect() -> Self {
        let socket = || -> Option<_> {
            let fd: i32 = std::env::var(CHANNEL).ok()?.parse().ok()?;
            if fd <= 2 {
                return None;
            }
            // SAFETY: Using the inherited number with fcntl does not assume
            // ownership. Only the newly duplicated FD is adopted by Rust.
            let raw = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 3) };
            if raw < 0 {
                return None;
            }
            let socket = unsafe { OwnedFd::from_raw_fd(raw) };
            if rustix::net::sockopt::socket_type(&socket).ok()? != rustix::net::SocketType::DGRAM {
                return None;
            }
            // Keep the original descriptor out of backend grandchildren.
            // It is inherited and remains owned by this process until exit.
            if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
                return None;
            }
            Some(socket)
        };
        Self(socket())
    }

    pub fn publish(&self, id: u64, transport: Transport, bytes: &[u8]) -> io::Result<u64> {
        let socket = self.0.as_ref().ok_or_else(invalid_handle)?;
        let file = match transport {
            Transport::Shared => shared(bytes)?,
            Transport::File => snapshot(bytes)?,
            Transport::Pipe => return Err(invalid_handle()),
        };
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut control = SendAncillaryBuffer::new(&mut space);
        let descriptors = [file.as_fd()];
        if !control.push(SendAncillaryMessage::ScmRights(&descriptors))
            || sendmsg(
                socket,
                &[IoSlice::new(&id.to_le_bytes())],
                &mut control,
                SendFlags::DONTWAIT,
            )? != 8
        {
            return Err(invalid_handle());
        }
        // The handle is in the private socket; the pipe carries only the ID.
        Ok(0)
    }

    pub fn release(&self, _: u64) {}
}

pub struct Receiver(Option<UnixDatagram>);

impl Receiver {
    pub fn receive(
        &self,
        id: u64,
        transport: Transport,
        handle: u64,
        length: usize,
    ) -> io::Result<Bytes> {
        let socket = self.0.as_ref().ok_or_else(invalid_handle)?;
        let mut payload = [0; 8];
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut control = RecvAncillaryBuffer::new(&mut space);
        #[cfg(target_os = "linux")]
        let flags = RecvFlags::CMSG_CLOEXEC;
        #[cfg(not(target_os = "linux"))]
        let flags = RecvFlags::empty();
        let message = recvmsg(
            socket,
            &mut [IoSliceMut::new(&mut payload)],
            &mut control,
            flags,
        )?;
        let mut files = control
            .drain()
            .flat_map(|message| match message {
                RecvAncillaryMessage::ScmRights(descriptors) => Some(descriptors),
                _ => None,
            })
            .flatten();
        let fd = files.next().ok_or_else(invalid_handle)?;
        if files.next().is_some()
            || handle != 0
            || u64::from_le_bytes(payload) != id
            || message.bytes != payload.len()
            || message
                .flags
                .intersects(ReturnFlags::TRUNC | ReturnFlags::CTRUNC)
        {
            return Err(invalid_handle());
        }
        fcntl_setfd(&fd, FdFlags::CLOEXEC)?;
        let file = File::from(fd);
        if file.metadata()?.len() != length as u64 {
            return Err(invalid_handle());
        }
        validate_mapping(&file, transport)?;
        // SAFETY: For memfd the receiver verifies write/grow/shrink seals.
        // Other mappings are private, unlinked snapshots whose trusted native
        // producer relinquishes write access before sending the descriptor.
        let mapping = unsafe { MmapOptions::new().len(length).map(&file)? };
        Ok(Bytes::from_owner(mapping))
    }
}

fn invalid_handle() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid bulk mapping handle")
}

fn snapshot(bytes: &[u8]) -> io::Result<File> {
    let directory = tempfile::tempdir()?;
    let mut file = tempfile::NamedTempFile::new_in(directory.path())?;
    file.write_all(bytes)?;
    let reader = File::open(file.path())?;
    file.close()?;
    Ok(reader)
}

#[cfg(target_os = "linux")]
fn seals() -> rustix::fs::SealFlags {
    use rustix::fs::SealFlags;
    SealFlags::WRITE | SealFlags::GROW | SealFlags::SHRINK | SealFlags::SEAL
}

#[cfg(target_os = "linux")]
fn shared(bytes: &[u8]) -> io::Result<File> {
    use rustix::fs::{MemfdFlags, fcntl_add_seals, memfd_create};
    let mut file = File::from(memfd_create(
        "weber-bulk",
        MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING,
    )?);
    file.write_all(bytes)?;
    fcntl_add_seals(&file, seals())?;
    Ok(file)
}

#[cfg(target_os = "macos")]
fn shared(bytes: &[u8]) -> io::Result<File> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = std::ffi::CString::new(format!("/wb{:x}.{serial:x}", std::process::id()))?;
    // SAFETY: The name is NUL-terminated and remains live across both calls.
    // O_EXCL creates a new private POSIX shm object. Adopt its FD exactly once.
    let raw = unsafe {
        libc::shm_open(
            name.as_ptr(),
            libc::O_CREAT | libc::O_EXCL | libc::O_RDWR,
            0o600,
        )
    };
    if raw < 0 {
        return Err(io::Error::last_os_error());
    }
    let file = unsafe { File::from_raw_fd(raw) };
    if unsafe { libc::shm_unlink(name.as_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    fcntl_setfd(&file, FdFlags::CLOEXEC)?;
    file.set_len(bytes.len() as u64)?;
    // SAFETY: This is the sole handle to an unpublished object of this size.
    let mut mapping = unsafe { MmapOptions::new().len(bytes.len()).map_mut(&file)? };
    mapping.copy_from_slice(bytes);
    drop(mapping);
    Ok(file)
}

fn validate_mapping(file: &File, transport: Transport) -> io::Result<()> {
    if transport == Transport::File {
        use rustix::fs::{OFlags, fcntl_getfl};
        use std::os::unix::fs::MetadataExt;
        let metadata = file.metadata()?;
        if !metadata.is_file()
            || metadata.nlink() != 0
            || fcntl_getfl(file)?.intersection(OFlags::ACCMODE) != OFlags::RDONLY
        {
            return Err(invalid_handle());
        }
    }
    #[cfg(target_os = "linux")]
    if transport == Transport::Shared && !rustix::fs::fcntl_get_seals(file)?.contains(seals()) {
        return Err(invalid_handle());
    }
    Ok(())
}
