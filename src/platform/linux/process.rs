use std::{
    os::unix::process::CommandExt,
    process::{Child, Command},
};

#[expect(
    unsafe_code,
    reason = "Async-signal-safe syscalls in pre_exec ensure an owned backend dies with its parent"
)]
fn prepare_backend(command: &mut Command) {
    let parent = std::process::id();
    command
        .env_remove("XDG_ACTIVATION_TOKEN")
        .env_remove("DESKTOP_STARTUP_ID")
        .process_group(0);
    unsafe {
        command.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::getppid() != parent as libc::pid_t {
                libc::raise(libc::SIGKILL);
            }
            Ok(())
        });
    }
}

#[expect(
    unsafe_code,
    reason = "Kill only the dedicated process group created for this owned backend"
)]
fn kill_backend_group(pid: u32) {
    unsafe {
        libc::kill(-(pid as libc::pid_t), libc::SIGKILL);
    }
}

pub(crate) struct BackendLifetime(u32);

impl BackendLifetime {
    pub(crate) fn terminate(&self) {
        kill_backend_group(self.0);
    }
}

pub(crate) fn start_backend(command: &mut Command) -> std::io::Result<(Child, BackendLifetime)> {
    prepare_backend(command);
    let child = command.spawn()?;
    let lifetime = BackendLifetime(child.id());
    Ok((child, lifetime))
}
