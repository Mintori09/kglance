//! Native outgoing drag-and-drop bridge between Iced tasks and `winit`.

use std::sync::{Arc, Mutex};

use crate::core::window;

/// Optional drag icon displayed under the pointer during a drag-and-drop session.
#[derive(Debug, Clone)]
pub struct DragIcon {
    /// Icon width in pixels.
    pub width: u32,
    /// Icon height in pixels.
    pub height: u32,
    /// Horizontal hotspot offset from the top-left corner.
    pub hotspot_x: i32,
    /// Vertical hotspot offset from the top-left corner.
    pub hotspot_y: i32,
    /// Non-premultiplied RGBA8888 pixels (`width * height * 4` bytes).
    pub rgba: Vec<u8>,
}

/// Callback invoked off the event-loop thread to produce bytes for a requested MIME type.
pub type DragDataProvider = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

/// Request payload for an outgoing native drag-and-drop session.
pub struct DragRequest {
    /// MIME types offered to drop targets, ordered by preference.
    pub mime_types: Vec<String>,
    /// Lazy data provider called when a drop target requests a MIME type.
    pub provider: DragDataProvider,
    /// Optional drag thumbnail icon.
    pub icon: Option<DragIcon>,
}

static PENDING_DRAG: Mutex<Option<(window::Id, DragRequest)>> = Mutex::new(None);

/// Queues a native drag-and-drop session to be dispatched on the next
/// `iced::window::run(id, |_| {})` execution for `id`.
pub fn queue_drag(id: window::Id, request: DragRequest) {
    if let Ok(mut pending) = PENDING_DRAG.lock() {
        *pending = Some((id, request));
    }
}

pub(crate) fn take_pending_drag(id: window::Id) -> Option<DragRequest> {
    let mut pending = PENDING_DRAG.lock().ok()?;
    match pending.as_ref() {
        Some((target_id, _)) if *target_id == id => pending.take().map(|(_, req)| req),
        _ => None,
    }
}

#[cfg(all(
    feature = "wayland",
    unix,
    not(any(
        target_os = "macos",
        target_os = "android",
        target_os = "ios",
        target_os = "redox"
    ))
))]
pub(crate) fn dispatch_drag(raw: &winit::window::Window, request: DragRequest) {
    use winit::platform::wayland::{WaylandDragIcon, WindowExtWayland};

    let icon = request.icon.map(|icon| WaylandDragIcon {
        width: icon.width,
        height: icon.height,
        hotspot_x: icon.hotspot_x,
        hotspot_y: icon.hotspot_y,
        rgba: icon.rgba,
    });

    if let Err(err) = raw.start_drag_and_drop(request.mime_types, request.provider, icon) {
        tracing::warn!("Wayland start_drag_and_drop failed: {err}");
    }
}

#[cfg(not(all(
    feature = "wayland",
    unix,
    not(any(
        target_os = "macos",
        target_os = "android",
        target_os = "ios",
        target_os = "redox"
    ))
)))]
pub(crate) fn dispatch_drag(_raw: &winit::window::Window, _request: DragRequest) {
    tracing::warn!("Native outgoing drag-and-drop is only supported on Wayland");
}
