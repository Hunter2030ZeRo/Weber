pub(crate) mod clipboard;
pub(crate) mod files;
pub(crate) mod fs;
#[cfg(feature = "layer-shell")]
pub(crate) mod layer;
pub(crate) mod memory;
mod portal_parent;
pub(crate) mod process;
pub(crate) mod system;

pub(crate) use portal_parent::Parent as WindowParent;

use crate::{host::Wake, telemetry::Telemetry};
use anyhow::Result;
use std::time::Instant;
use winit::{
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy, OwnedDisplayHandle},
    platform::{
        startup_notify::{WindowAttributesExtStartupNotify, WindowExtStartupNotify},
        wayland::{EventLoopBuilderExtWayland, WindowAttributesExtWayland, WindowExtWayland},
    },
    raw_window_handle::HasDisplayHandle,
    window::{ActivationToken, Window, WindowAttributes},
};

pub(crate) fn event_loop() -> Result<EventLoop<Wake>> {
    Ok(EventLoop::<Wake>::with_user_event()
        .with_wayland()
        .build()?)
}

pub(crate) fn startup_activation() -> Option<ActivationToken> {
    std::env::var("XDG_ACTIVATION_TOKEN")
        .ok()
        .filter(|token| !token.is_empty())
        .map(ActivationToken::from_raw)
}

pub(crate) fn window_attributes(
    attributes: WindowAttributes,
    app_id: &str,
    activation: Option<ActivationToken>,
) -> WindowAttributes {
    let attributes = attributes.with_name(app_id, app_id);
    match activation {
        Some(token) => attributes.with_activation_token(token),
        None => attributes,
    }
}

pub(crate) fn request_activation_token(
    window: &Window,
) -> Option<winit::event_loop::AsyncRequestSerial> {
    window.request_activation_token().ok()
}

#[inline]
pub(crate) fn set_ime_surrounding_text(
    window: &Window,
    text: String,
    cursor: usize,
    anchor: usize,
    input_method: bool,
) {
    window.set_ime_surrounding_text(text, cursor, anchor, input_method);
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
        "notifications": true,
    })
}

#[derive(Default)]
pub(crate) struct Desktop {
    exporter: Option<portal_parent::Exporter>,
    // The clipboard queue and parent exporter borrow this connection.
    _display: Option<OwnedDisplayHandle>,
}

impl Desktop {
    pub(crate) fn attach(
        &mut self,
        event_loop: &ActiveEventLoop,
        proxy: EventLoopProxy<Wake>,
    ) -> Result<()> {
        self._display = Some(event_loop.owned_display_handle());
        clipboard::attach(event_loop.display_handle()?, proxy)
    }

    pub(crate) fn initialize_window_parents(
        &mut self,
        event_loop: &ActiveEventLoop,
        telemetry: &Telemetry,
    ) {
        // Register after the clipboard queue has initialized and Servo logging is installed.
        let started = Instant::now();
        self.exporter = event_loop.display_handle().ok().and_then(|display| {
            match portal_parent::Exporter::new(display) {
                Ok(exporter) => Some(exporter),
                Err(error) => {
                    telemetry.emit(serde_json::json!({"stage":"portal-parent-initialization", "error":error.to_string()}));
                    log::warn!("Portal parenting unavailable: {error}");
                    None
                }
            }
        });
        telemetry.emit(serde_json::json!({
            "stage": "portal-parent-initialized",
            "available": self.exporter.is_some(),
            "elapsedMs": started.elapsed().as_secs_f64() * 1000.0,
        }));
    }

    pub(crate) fn window_parent(&mut self, _id: u64, window: &Window) -> Option<WindowParent> {
        match self.exporter.as_mut()?.export(window) {
            Ok(parent) => parent,
            Err(error) => {
                log::warn!("Portal parent export unavailable: {error}");
                None
            }
        }
    }

    pub(crate) fn detach(&mut self) {
        clipboard::shutdown();
        self.exporter.take();
    }
}
