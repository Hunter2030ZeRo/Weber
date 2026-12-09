use anyhow::{Result, anyhow, ensure};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::BTreeMap, io, ptr};
use windows_sys::Win32::{
    Foundation::HWND,
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable,
            OpenClipboard, SetClipboardData,
        },
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        Ole::CF_UNICODETEXT,
    },
};

use crate::platform::requests::Requests;

const MAX_TEXT: usize = 262_144;
const TEXT_FORMAT: u32 = CF_UNICODETEXT as u32;
static REQUESTS: Requests<16> = Requests::new();

thread_local! {
    static WINDOWS: RefCell<BTreeMap<u64, isize>> = const { RefCell::new(BTreeMap::new()) };
}

pub(super) fn remember_window(id: u64, hwnd: isize) {
    WINDOWS.with(|windows| windows.borrow_mut().insert(id, hwnd));
}

pub(super) fn forget_window(id: u64) {
    WINDOWS.with(|windows| windows.borrow_mut().remove(&id));
}

struct Clipboard;
impl Drop for Clipboard {
    #[expect(
        unsafe_code,
        reason = "A guard exists only after this thread opens the clipboard"
    )]
    fn drop(&mut self) {
        // SAFETY: This thread successfully called OpenClipboard.
        unsafe { CloseClipboard() };
    }
}

fn open(owner: u64) -> Result<Clipboard> {
    let hwnd = WINDOWS
        .with(|windows| windows.borrow().get(&owner).copied())
        .ok_or_else(|| anyhow!("Clipboard window is closed"))?;
    #[expect(
        unsafe_code,
        reason = "The window guard retains the HWND on this thread"
    )]
    // SAFETY: The parent handle was registered from a live window and is
    // removed on the UI thread before that window is destroyed.
    if unsafe { OpenClipboard(hwnd as HWND) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(Clipboard)
}

#[expect(
    unsafe_code,
    reason = "Access system-owned movable text only under the clipboard lock"
)]
fn read(owner: u64) -> Result<String> {
    let _clipboard = open(owner)?;
    // SAFETY: Clipboard is open on the calling thread and owns the returned handle.
    unsafe {
        if IsClipboardFormatAvailable(TEXT_FORMAT) == 0 {
            return Ok(String::new());
        }
        let text = GetClipboardData(TEXT_FORMAT);
        ensure!(
            !text.is_null(),
            "Could not read clipboard text: {}",
            io::Error::last_os_error()
        );
        let count = (GlobalSize(text) / size_of::<u16>()).min(MAX_TEXT + 1);
        let data = GlobalLock(text).cast::<u16>();
        ensure!(
            !data.is_null(),
            "Could not lock clipboard text: {}",
            io::Error::last_os_error()
        );
        let result = {
            let text = std::slice::from_raw_parts(data, count);
            text.iter()
                .position(|unit| *unit == 0)
                .ok_or_else(|| anyhow!("Clipboard text is too large or unterminated"))
                .and_then(|end| String::from_utf16(&text[..end]).map_err(Into::into))
        };
        GlobalUnlock(text);
        let result = result?;
        ensure!(
            result.len() <= MAX_TEXT,
            "Clipboard text exceeds {MAX_TEXT} UTF-8 bytes"
        );
        Ok(result)
    }
}

#[expect(
    unsafe_code,
    reason = "Transfer one unlocked GMEM_MOVEABLE buffer to Win32 on success"
)]
fn replace(owner: u64, text: Option<&str>) -> Result<Value> {
    let units = text
        .map(|text| {
            ensure!(
                text.len() <= MAX_TEXT,
                "Clipboard text exceeds {MAX_TEXT} UTF-8 bytes"
            );
            ensure!(!text.contains('\0'), "Clipboard text must not contain NUL");
            Ok::<_, anyhow::Error>(text.encode_utf16().chain([0]).collect::<Vec<_>>())
        })
        .transpose()?;
    let _clipboard = open(owner)?;
    // SAFETY: Win32 clipboard is open; the buffer is owned by this function
    // until SetClipboardData succeeds and the system takes ownership.
    unsafe {
        ensure!(
            EmptyClipboard() != 0,
            "Could not clear clipboard: {}",
            io::Error::last_os_error()
        );
        if let Some(units) = units {
            let handle = GlobalAlloc(GMEM_MOVEABLE, units.len() * size_of::<u16>());
            ensure!(!handle.is_null(), "Could not allocate clipboard buffer");
            let buffer = GlobalLock(handle).cast::<u16>();
            if !buffer.is_null() {
                ptr::copy_nonoverlapping(units.as_ptr(), buffer, units.len());
                GlobalUnlock(handle);
                if !SetClipboardData(TEXT_FORMAT, handle).is_null() {
                    return Ok(Value::Null);
                }
            }
            let error = io::Error::last_os_error();
            windows_sys::Win32::Foundation::GlobalFree(handle);
            return Err(error.into());
        }
    }
    Ok(Value::Null)
}

pub fn submit(owner: u64, request: Value) -> Result<Value> {
    REQUESTS.complete(owner, || match request["action"].as_str() {
        Some("read") => Ok(json!(read(owner)?)),
        Some("write") => replace(
            owner,
            Some(
                request["text"]
                    .as_str()
                    .ok_or_else(|| anyhow!("Clipboard text must be a string"))?,
            ),
        ),
        Some("clear") => replace(owner, None),
        _ => Err(anyhow!("Unknown clipboard action")),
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
    WINDOWS.with(|windows| windows.borrow_mut().clear());
}

pub fn browser(owner: u64, contents: Option<String>, request: Option<servo::StringRequest>) {
    let result = match contents {
        Some(text) => replace(owner, Some(&text)).map(|_| String::new()),
        None => read(owner),
    };
    match (request, result) {
        (Some(request), Ok(result)) => request.success(result),
        (Some(request), Err(error)) => request.failure(error.to_string()),
        (None, Ok(_)) => {}
        (None, Err(error)) => log::warn!("Browser clipboard: {error}"),
    }
}

pub fn browser_clear(owner: u64) {
    if let Err(error) = replace(owner, None) {
        log::warn!("Browser clipboard: {error}");
    }
}
