use anyhow::{Result, anyhow, ensure};
use block2::RcBlock;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSModalResponseAbort, NSModalResponseOK, NSOpenPanel, NSSavePanel};
use objc2_foundation::{NSArray, NSString, NSURL};
use objc2_uniform_type_identifiers::UTType;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

use crate::{
    files::{read_text, replace_text, validate},
    platform::requests::Requests,
};

static REQUESTS: Requests<1> = Requests::new();
struct Sheet {
    owner: u64,
    panel: Retained<NSSavePanel>,
    cancelled: Arc<AtomicBool>,
}

thread_local! {
    static SHEET: RefCell<Option<Sheet>> = const { RefCell::new(None) };
}

pub fn submit(owner: u64, request: Value, _parent: String) -> Result<Value> {
    validate(&request)?;
    let mtm = MainThreadMarker::new().ok_or_else(|| anyhow!("AppKit requires the main thread"))?;
    let parent =
        super::parent_window(owner).ok_or_else(|| anyhow!("File chooser window is closed"))?;
    let panel = create_panel(&request, mtm);
    let (id, cancelled, send) = REQUESTS.reserve(owner)?;
    let completion = RcBlock::new({
        let cancelled = cancelled.clone();
        move |response| {
            complete(owner, &request, response, &cancelled, &send);
        }
    });
    SHEET.with(|sheet| {
        sheet.replace(Some(Sheet {
            owner,
            panel: panel.clone(),
            cancelled,
        }));
    });
    panel.beginSheetModalForWindow_completionHandler(&parent, &completion);
    Ok(json!({"id": id}))
}

fn create_panel(request: &Value, mtm: MainThreadMarker) -> Retained<NSSavePanel> {
    let action = request["action"].as_str();
    let save = action == Some("save");
    let folder = action == Some("pick-folder");
    let panel = if save {
        NSSavePanel::savePanel(mtm)
    } else {
        let open = NSOpenPanel::openPanel(mtm);
        open.setCanChooseFiles(!folder);
        open.setCanChooseDirectories(folder);
        Retained::into_super(open)
    };
    panel.setTitle(Some(&NSString::from_str(if save {
        "Save text file"
    } else if folder {
        "Open folder"
    } else {
        "Open file"
    })));
    if let Some(directory) = request["directory"].as_str() {
        let url = NSURL::fileURLWithPath_isDirectory(&NSString::from_str(directory), true);
        panel.setDirectoryURL(Some(&url));
    }
    if let Some(name) = request["name"].as_str() {
        if save {
            panel.setNameFieldStringValue(&NSString::from_str(name));
        } else if action == Some("pick") {
            let extension = name.strip_prefix("*.").or_else(|| {
                Path::new(name)
                    .extension()
                    .and_then(std::ffi::OsStr::to_str)
            });
            if let Some(extension) = extension
                && let Some(kind) =
                    UTType::typeWithFilenameExtension(&NSString::from_str(extension))
            {
                panel.setAllowedContentTypes(&NSArray::from_retained_slice(&[kind]));
            }
        }
    }
    panel
}

fn complete(
    owner: u64,
    request: &Value,
    response: isize,
    cancelled: &Arc<AtomicBool>,
    send: &mpsc::SyncSender<Result<Value, String>>,
) {
    let sheet = SHEET.with(|sheet| {
        let mut sheet = sheet.borrow_mut();
        if sheet
            .as_ref()
            .is_some_and(|sheet| Arc::ptr_eq(&sheet.cancelled, cancelled))
        {
            sheet.take()
        } else {
            None
        }
    });
    let Some(sheet) = sheet else {
        return;
    };
    sheet.panel.orderOut(None);
    if cancelled.load(Ordering::Acquire) {
        return;
    }
    if response != NSModalResponseOK {
        let result = if response == NSModalResponseAbort {
            Err("Could not open the native file chooser".into())
        } else {
            Ok(Value::Null)
        };
        let _ = send.send(result);
        return;
    }
    let Some(path) = sheet
        .panel
        .URL()
        .and_then(|url| url.path())
        .map(|path| PathBuf::from(path.to_string()))
    else {
        let _ = send.send(Err("File chooser did not return a local path".into()));
        return;
    };
    let request = request.clone();
    let cancelled = cancelled.clone();
    let reply = send.clone();
    if let Err(error) = std::thread::Builder::new()
        .name("WeberFileDialog".into())
        .spawn(move || {
            let result =
                selected(owner, &request, &path, &cancelled).map_err(|error| error.to_string());
            let _ = reply.send(result);
        })
    {
        let _ = send.send(Err(error.to_string()));
    }
}

fn selected(owner: u64, request: &Value, path: &Path, cancelled: &AtomicBool) -> Result<Value> {
    ensure!(!cancelled.load(Ordering::Acquire), "File request cancelled");
    if matches!(
        request["action"].as_str(),
        Some("pick" | "pick-file" | "pick-folder")
    ) {
        if request["action"] == "pick"
            && let Some(name) = request["name"].as_str()
            && !name.starts_with("*.")
        {
            ensure!(
                path.file_name().is_some_and(|file| file == name),
                "Expected {name}"
            );
        }
        return Ok(json!({"path": path}));
    }
    let name = path
        .file_name()
        .ok_or_else(|| anyhow!("Selected file name missing"))?
        .to_string_lossy();
    if request["action"] == "save" {
        let text = request["text"]
            .as_str()
            .ok_or_else(|| anyhow!("File text missing"))?;
        replace_text(path, text, owner)?;
        Ok(json!({"name": name}))
    } else {
        Ok(json!({"name": name, "text": read_text(path)?}))
    }
}

#[expect(
    unsafe_code,
    reason = "Cancel an AppKit panel on the main thread with a nil sender"
)]
fn cancel_sheet(owner: Option<u64>) {
    let sheet = SHEET.with(|sheet| {
        let mut sheet = sheet.borrow_mut();
        if sheet
            .as_ref()
            .is_some_and(|sheet| owner.is_none_or(|owner| sheet.owner == owner))
        {
            sheet.take()
        } else {
            None
        }
    });
    if let Some(sheet) = sheet {
        // SAFETY: The thread-local storage holds an AppKit object on its
        // owning main thread. Release its RefCell borrow before calling AppKit.
        unsafe { sheet.panel.cancel(None) };
    }
}

pub fn poll(owner: u64, request: &Value) -> Result<Value> {
    REQUESTS.poll(owner, request)
}
pub fn cancel(owner: u64, request: &Value) -> Result<()> {
    REQUESTS.cancel(owner, request)?;
    cancel_sheet(Some(owner));
    Ok(())
}
pub fn close_window(owner: u64) {
    REQUESTS.close_window(owner);
    cancel_sheet(Some(owner));
}
pub fn shutdown() {
    REQUESTS.shutdown();
    cancel_sheet(None);
}
