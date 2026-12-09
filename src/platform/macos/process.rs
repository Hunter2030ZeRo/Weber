use std::{
    io,
    os::unix::process::CommandExt,
    process::{Child, Command},
};

pub(crate) struct BackendLifetime(u32);

impl BackendLifetime {
    #[expect(
        unsafe_code,
        reason = "Terminate only the owned backend's process group"
    )]
    pub(crate) fn terminate(&self) {
        // SAFETY: start_backend creates a dedicated process group with the
        // child PID as its group ID.
        unsafe { libc::kill(-(self.0 as libc::pid_t), libc::SIGKILL) };
    }
}

pub(crate) fn start_backend(command: &mut Command) -> io::Result<(Child, BackendLifetime)> {
    let child = command.process_group(0).spawn()?;
    let lifetime = BackendLifetime(child.id());
    Ok((child, lifetime))
}
