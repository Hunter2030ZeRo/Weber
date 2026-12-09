use anyhow::{Result, anyhow, ensure};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    ffi::OsString,
    io,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND},
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize,
        },
        UI::{
            Shell::{
                Common::COMDLG_FILTERSPEC, FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST,
                FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
                FileOpenDialog, FileSaveDialog, IFileDialog, IShellItem,
                SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
            },
            WindowsAndMessaging::{IsWindow, KillTimer, SetTimer},
        },
    },
    core::{HRESULT, HSTRING, w},
};

use crate::files::{read_text, replace_text, validate};
use crate::platform::requests::Requests;

static REQUESTS: Requests<1> = Requests::new();
static BUSY: AtomicBool = AtomicBool::new(false);

struct Busy;

impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

pub fn submit(owner: u64, request: Value, parent: String) -> Result<Value> {
    validate(&request)?;
    let hwnd = parent.parse::<isize>()?;
    ensure!(
        !BUSY.swap(true, Ordering::AcqRel),
        "A file chooser is already open"
    );
    let busy = Busy;
    REQUESTS.spawn(owner, "WeberFileDialog", move |cancelled| {
        let _busy = busy;
        let Some(path) = choose(&request, hwnd, &cancelled)? else {
            return Ok(Value::Null);
        };
        ensure!(!cancelled.load(Ordering::Acquire), "File request cancelled");
        if matches!(
            request["action"].as_str(),
            Some("pick" | "pick-file" | "pick-folder")
        ) {
            return Ok(
                json!({"path": path.to_str().ok_or_else(|| anyhow!("File path is not Unicode"))?}),
            );
        }
        let name = path
            .file_name()
            .ok_or_else(|| anyhow!("Selected file name missing"))?
            .to_string_lossy();
        if request["action"] == "save" {
            let text = request["text"]
                .as_str()
                .ok_or_else(|| anyhow!("File text missing"))?;
            replace_text(&path, text, owner)?;
            Ok(json!({"name": name}))
        } else {
            Ok(json!({"name": name, "text": read_text(&path)?}))
        }
    })
}

pub fn poll(owner: u64, request: &Value) -> Result<Value> {
    REQUESTS.poll(owner, request)
}
pub fn cancel(owner: u64, request: &Value) -> Result<()> {
    REQUESTS.cancel(owner, request)
}
pub fn close_window(owner: u64) {
    REQUESTS.close_window(owner);
}
pub fn shutdown() {
    REQUESTS.shutdown();
}

pub(super) struct Apartment;

impl Apartment {
    #[expect(unsafe_code, reason = "Initialize COM on the calling worker thread")]
    pub(super) fn initialize() -> Result<Self> {
        // SAFETY: The thread keeps this guard until its COM objects are dropped.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
        Ok(Self)
    }
}
impl Drop for Apartment {
    #[expect(
        unsafe_code,
        reason = "Balance successful CoInitializeEx on the same worker thread"
    )]
    fn drop(&mut self) {
        // SAFETY: Constructed only after this thread's successful initialization.
        unsafe { CoUninitialize() };
    }
}

struct Modal {
    dialog: IFileDialog,
    cancelled: Arc<AtomicBool>,
    deadline: Instant,
}

thread_local! {
    static MODAL: RefCell<Option<Modal>> = const { RefCell::new(None) };
}
struct CancellationTimer(usize);

impl CancellationTimer {
    #[expect(
        unsafe_code,
        reason = "The callback runs on the dialog STA during its modal loop"
    )]
    fn start(dialog: IFileDialog, cancelled: Arc<AtomicBool>) -> Result<Self> {
        // SAFETY: This STA owns the thread-local callback state until Drop.
        let timer = unsafe { SetTimer(None, 0, 100, Some(check_cancelled)) };
        ensure!(
            timer != 0,
            "Could not install file dialog cancellation: {}",
            io::Error::last_os_error()
        );
        MODAL.with(|modal| {
            modal.replace(Some(Modal {
                dialog,
                cancelled,
                deadline: Instant::now() + Duration::from_secs(120),
            }))
        });
        Ok(Self(timer))
    }
}
impl Drop for CancellationTimer {
    #[expect(
        unsafe_code,
        reason = "Remove a timer owned by this STA before clearing callback state"
    )]
    fn drop(&mut self) {
        // SAFETY: Same thread that called SetTimer.
        let _ = unsafe { KillTimer(None, self.0) };
        MODAL.with(|modal| modal.replace(None));
    }
}

#[expect(
    unsafe_code,
    reason = "Close a native dialog only on its owning COM apartment"
)]
unsafe extern "system" fn check_cancelled(_: HWND, _: u32, _: usize, _: u32) {
    let dialog = MODAL.with(|modal| {
        modal.try_borrow().ok().and_then(|modal| {
            let modal = modal.as_ref()?;
            (modal.cancelled.load(Ordering::Acquire) || Instant::now() >= modal.deadline)
                .then(|| modal.dialog.clone())
        })
    });
    if let Some(dialog) = dialog {
        // SAFETY: The interface belongs to this STA and is retained by the clone.
        let _ = unsafe { dialog.Close(HRESULT::from_win32(ERROR_CANCELLED.0)) };
    }
}

#[expect(unsafe_code, reason = "Use the system file dialog on a dedicated STA")]
fn choose(request: &Value, owner: isize, cancelled: &Arc<AtomicBool>) -> Result<Option<PathBuf>> {
    let _apartment = Apartment::initialize()?;
    let owner = HWND(owner as _);
    let action = request["action"].as_str();
    let save = action == Some("save");
    let folder = action == Some("pick-folder");
    // SAFETY: All dialog operations and its cancellation run on this STA.
    // The window handle is from the native window registry, never from JS.
    unsafe {
        ensure!(
            IsWindow(Some(owner)).as_bool(),
            "File dialog window is closed"
        );
        ensure!(!cancelled.load(Ordering::Acquire), "File request cancelled");
        let class = if save {
            &FileSaveDialog
        } else {
            &FileOpenDialog
        };
        let dialog: IFileDialog = CoCreateInstance(class, None, CLSCTX_INPROC_SERVER)?;
        let mut options = dialog.GetOptions()?
            | FOS_FORCEFILESYSTEM
            | FOS_PATHMUSTEXIST
            | FOS_NOCHANGEDIR
            | FOS_DONTADDTORECENT;
        if folder {
            options |= FOS_PICKFOLDERS;
        } else if !save {
            options |= FOS_FILEMUSTEXIST;
        }
        dialog.SetOptions(options)?;
        dialog.SetTitle(if save {
            w!("Save text file")
        } else if folder {
            w!("Open folder")
        } else {
            w!("Open file")
        })?;
        if let Some(directory) = request["directory"].as_str() {
            let directory: IShellItem =
                SHCreateItemFromParsingName(&HSTRING::from(directory), None)?;
            dialog.SetFolder(&directory)?;
        }
        if let Some(name) = request["name"].as_str() {
            let name = HSTRING::from(name);
            if save {
                dialog.SetFileName(&name)?;
            } else if action == Some("pick") {
                dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: w!("Requested file"),
                    pszSpec: windows::core::PCWSTR(name.as_ptr()),
                }])?;
            }
        }
        let _timer = CancellationTimer::start(dialog.clone(), cancelled.clone())?;
        match dialog.Show(Some(owner)) {
            Ok(()) => {}
            Err(error) if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => {
                return Ok(None);
            }
            Err(error) => return Err(error.into()),
        }
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let result = OsString::from_wide(path.as_wide());
        CoTaskMemFree(Some(path.as_ptr().cast()));
        Ok(Some(result.into()))
    }
}
