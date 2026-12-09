use std::{
    io,
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    process::{Child, Command},
    ptr,
};
use windows_sys::Win32::System::{
    JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject,
    },
    Threading::CREATE_NO_WINDOW,
};

pub(crate) struct BackendLifetime(OwnedHandle);

impl BackendLifetime {
    #[expect(
        unsafe_code,
        reason = "An owned Job handle remains valid until Bridge teardown"
    )]
    pub(crate) fn terminate(&self) {
        // SAFETY: The owned handle names only the app backend's job.
        unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) };
    }
}

#[expect(
    unsafe_code,
    reason = "Creates and configures a private Job and assigns the spawned child"
)]
pub(crate) fn start_backend(command: &mut Command) -> io::Result<(Child, BackendLifetime)> {
    // SAFETY: No security attributes or name. Transfer a successful handle
    // exactly once into OwnedHandle before any fallible operation.
    let handle = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    let job = BackendLifetime(unsafe { OwnedHandle::from_raw_handle(handle) });
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: The information class and byte size match the live initialized struct.
    if unsafe {
        SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            std::mem::size_of_val(&limits) as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let mut child = command.creation_flags(CREATE_NO_WINDOW).spawn()?;
    // SAFETY: The job and process handles are owned locally and are live.
    if unsafe { AssignProcessToJobObject(handle, child.as_raw_handle()) } == 0 {
        let error = io::Error::last_os_error();
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    Ok((child, job))
}
