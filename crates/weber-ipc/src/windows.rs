use crate::Transport;
use bytes::Bytes;
use std::{
    io::{self, Write},
    os::windows::io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle},
    process::{Child, Command},
    ptr,
};
use windows_sys::Win32::{
    Foundation::{DuplicateHandle, HANDLE, INVALID_HANDLE_VALUE},
    System::{
        Memory::{
            CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS,
            MapViewOfFile, PAGE_READONLY, PAGE_READWRITE, UnmapViewOfFile,
        },
        Threading::GetCurrentProcess,
    },
};

pub struct Setup;
impl Setup {
    pub fn prepare(_: &mut Command) -> Self {
        Self
    }
    pub fn connect(self, child: &Child) -> Receiver {
        Receiver(child.as_handle().try_clone_to_owned().ok())
    }
}

pub struct Publisher(Option<(u64, OwnedHandle)>);
impl Publisher {
    pub fn connect() -> Self {
        Self(None)
    }

    pub fn publish(&mut self, id: u64, transport: Transport, bytes: &[u8]) -> io::Result<u64> {
        if self.0.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "Mapping is still being read",
            ));
        }
        let length = bytes.len();
        let mapping = match transport {
            Transport::Shared => {
                let mapping = create(INVALID_HANDLE_VALUE, length, PAGE_READWRITE)?;
                let view = View::map(&mapping, FILE_MAP_WRITE, length)?;
                // SAFETY: The freshly created, unpublished view is writable,
                // spans length bytes, and does not alias bytes.
                unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), view.0.Value.cast(), length) };
                mapping
            }
            Transport::File => {
                let mut snapshot = tempfile::tempfile()?;
                snapshot.write_all(bytes)?;
                create(snapshot.as_raw_handle(), length, PAGE_READONLY)?
            }
            Transport::Pipe => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Expected mapping transport",
                ));
            }
        };
        let handle = mapping.as_raw_handle() as usize as u64;
        self.0 = Some((id, mapping));
        Ok(handle)
    }

    pub fn release(&mut self, id: u64) {
        if self.0.as_ref().is_some_and(|(current, _)| *current == id) {
            self.0.take();
        }
    }
}

pub struct Receiver(Option<OwnedHandle>);
impl Receiver {
    pub fn receive(&self, _: u64, _: Transport, handle: u64, length: usize) -> io::Result<Bytes> {
        let child = self.0.as_ref().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotConnected,
                "Missing backend process handle",
            )
        })?;
        let raw: usize = handle.try_into().map_err(io::Error::other)?;
        if raw == 0 || raw > isize::MAX as usize {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid backend mapping handle",
            ));
        }
        let mut local = ptr::null_mut();
        // SAFETY: Only duplicate from the owned child process, never interpret
        // its handle in our handle table. Limit access to read-only.
        if unsafe {
            DuplicateHandle(
                child.as_raw_handle(),
                raw as HANDLE,
                GetCurrentProcess(),
                &mut local,
                FILE_MAP_READ,
                0,
                0,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let mapping = unsafe { OwnedHandle::from_raw_handle(local) };
        let view = View::map(&mapping, FILE_MAP_READ, length)?;
        Ok(Bytes::from_owner(ReadView { view, length }))
    }
}

fn create(file: HANDLE, length: usize, protection: u32) -> io::Result<OwnedHandle> {
    let size: u32 = length.try_into().map_err(io::Error::other)?;
    // SAFETY: The file is live or is INVALID_HANDLE_VALUE for pagefile-backed
    // storage. No name, inheritance, or external security pointer is used.
    let handle = unsafe { CreateFileMappingW(file, ptr::null(), protection, 0, size, ptr::null()) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

struct View(MEMORY_MAPPED_VIEW_ADDRESS);
impl View {
    fn map(mapping: &OwnedHandle, access: u32, length: usize) -> io::Result<Self> {
        // SAFETY: The handle is owned for the duration of the call and the
        // kernel validates the section access and range.
        let view = unsafe { MapViewOfFile(mapping.as_raw_handle(), access, 0, 0, length) };
        if view.Value.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(view))
    }
}
impl Drop for View {
    fn drop(&mut self) {
        // SAFETY: The view is live and our RAII wrapper unmaps it exactly once.
        unsafe { UnmapViewOfFile(self.0) };
    }
}

struct ReadView {
    view: View,
    length: usize,
}

// SAFETY: The receiver constructs this only with a read-only section view.
// The initialized snapshot is immutable and Windows allows a mapped view to
// be read and unmapped from any thread in the receiving process.
unsafe impl Send for ReadView {}

impl AsRef<[u8]> for ReadView {
    fn as_ref(&self) -> &[u8] {
        // SAFETY: MapViewOfFile validated the full length. The owned view
        // remains live for this borrow and no writer retains the snapshot.
        unsafe { std::slice::from_raw_parts(self.view.0.Value.cast(), self.length) }
    }
}
