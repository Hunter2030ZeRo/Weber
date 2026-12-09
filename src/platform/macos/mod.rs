pub(crate) mod clipboard;
pub(crate) mod files;
pub(crate) mod fs;
pub(crate) mod memory;
pub(crate) mod process;
pub(crate) mod system;

use crate::{host::Wake, telemetry::Telemetry};
use anyhow::Result;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSView, NSWindow};
use std::{cell::RefCell, collections::BTreeMap};
use winit::{
    event_loop::{ActiveEventLoop, AsyncRequestSerial, EventLoop, EventLoopProxy},
    platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS},
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::{ActivationToken, Window, WindowAttributes},
};

thread_local! {
    static WINDOWS: RefCell<BTreeMap<u64, Retained<NSWindow>>> = const { RefCell::new(BTreeMap::new()) };
}

pub(crate) fn event_loop() -> Result<EventLoop<Wake>> {
    Ok(EventLoop::<Wake>::with_user_event()
        .with_activation_policy(ActivationPolicy::Regular)
        .build()?)
}

pub(crate) fn startup_activation() -> Option<ActivationToken> {
    None
}

pub(crate) fn window_attributes(
    attributes: WindowAttributes,
    _app_id: &str,
    _activation: Option<ActivationToken>,
) -> WindowAttributes {
    attributes
}

pub(crate) fn request_activation_token(_window: &Window) -> Option<AsyncRequestSerial> {
    None
}

// Winit's AppKit implementation owns composition and candidate positioning.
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
        WINDOWS.with(|windows| windows.borrow_mut().remove(&self.id));
    }
}

fn parent_window(id: u64) -> Option<Retained<NSWindow>> {
    WINDOWS.with(|windows| windows.borrow().get(&id).cloned())
}

#[derive(Default)]
pub(crate) struct Desktop;

impl Desktop {
    pub(crate) fn attach(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _proxy: EventLoopProxy<Wake>,
    ) -> Result<()> {
        MainThreadMarker::new()
            .ok_or_else(|| anyhow::anyhow!("AppKit requires the main thread"))?;
        Ok(())
    }

    pub(crate) fn initialize_window_parents(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _telemetry: &Telemetry,
    ) {
    }

    #[expect(
        unsafe_code,
        reason = "Borrow the AppKit NSView from a live winit window"
    )]
    pub(crate) fn window_parent(&mut self, id: u64, window: &Window) -> Option<WindowParent> {
        let _main = MainThreadMarker::new()?;
        let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: Winit owns the live NSView; only use the reference to obtain
        // a retained NSWindow on the main thread.
        let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        let parent = view.window()?;
        WINDOWS.with(|windows| windows.borrow_mut().insert(id, parent));
        Some(WindowParent {
            identifier: id.to_string(),
            id,
        })
    }

    pub(crate) fn detach(&mut self) {
        clipboard::shutdown();
        WINDOWS.with(|windows| windows.borrow_mut().clear());
    }
}
