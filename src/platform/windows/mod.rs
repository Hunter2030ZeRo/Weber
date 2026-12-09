pub(crate) mod clipboard;
pub(crate) mod files;
pub(crate) mod fs;
pub(crate) mod memory;
pub(crate) mod process;
mod requests;
pub(crate) mod system;

use crate::{host::Wake, telemetry::Telemetry};
use anyhow::Result;
use winit::{
    event_loop::{ActiveEventLoop, AsyncRequestSerial, EventLoop, EventLoopProxy},
    platform::windows::WindowAttributesExtWindows,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::{ActivationToken, Window, WindowAttributes},
};

pub(crate) fn event_loop() -> Result<EventLoop<Wake>> {
    Ok(EventLoop::<Wake>::with_user_event().build()?)
}

pub(crate) fn startup_activation() -> Option<ActivationToken> {
    None
}

pub(crate) fn window_attributes(
    attributes: WindowAttributes,
    app_id: &str,
    _activation: Option<ActivationToken>,
) -> WindowAttributes {
    attributes.with_class_name(app_id.to_owned())
}

pub(crate) fn request_activation_token(_window: &Window) -> Option<AsyncRequestSerial> {
    None
}

// Winit handles native IME enablement, composition events and the candidate
// rectangle. Its Windows backend has no surrounding-text interface.
pub(crate) fn set_ime_surrounding_text(
    _window: &Window,
    _text: String,
    _cursor: usize,
    _anchor: usize,
    _input_method: bool,
) {
}

pub(crate) fn capabilities() -> serde_json::Value {
    serde_json::json!({
        "minimize": true,
        "restoreMinimized": false,
        "visibility": false,
        "absolutePosition": false,
        "alwaysOnTop": false,
        "decorations": true,
        "drag": true,
        "externalUrl": true,
        "notifications": false,
    })
}

pub(crate) struct WindowParent {
    pub identifier: String,
    id: u64,
}

impl Drop for WindowParent {
    fn drop(&mut self) {
        clipboard::forget_window(self.id);
    }
}

#[derive(Default)]
pub(crate) struct Desktop;

impl Desktop {
    pub(crate) fn attach(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _proxy: EventLoopProxy<Wake>,
    ) -> Result<()> {
        Ok(())
    }

    pub(crate) fn initialize_window_parents(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _telemetry: &Telemetry,
    ) {
    }

    pub(crate) fn window_parent(&mut self, id: u64, window: &Window) -> Option<WindowParent> {
        let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        let hwnd = handle.hwnd.get();
        clipboard::remember_window(id, hwnd);
        Some(WindowParent {
            identifier: hwnd.to_string(),
            id,
        })
    }

    pub(crate) fn detach(&mut self) {
        clipboard::shutdown();
    }
}
