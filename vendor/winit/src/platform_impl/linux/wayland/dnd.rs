//! Native Wayland outgoing Drag-and-Drop (`wl_data_device.start_drag`) support.

use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::{Arc, Mutex};

use ahash::AHashMap;

use sctk::compositor::CompositorState;
use sctk::data_device_manager::data_device::{DataDevice, DataDeviceHandler};
use sctk::data_device_manager::data_offer::DataOfferHandler;
use sctk::data_device_manager::data_source::{DataSourceHandler, DragSource};
use sctk::data_device_manager::{DataDeviceManagerState, WritePipe};
use sctk::reexports::client::backend::ObjectId;
use sctk::reexports::client::globals::{BindError, GlobalList};
use sctk::reexports::client::protocol::wl_data_device::WlDataDevice;
use sctk::reexports::client::protocol::wl_data_device_manager::DndAction;
use sctk::reexports::client::protocol::wl_data_source::WlDataSource;
use sctk::reexports::client::protocol::wl_seat::WlSeat;
use sctk::reexports::client::protocol::wl_shm::Format;
use sctk::reexports::client::protocol::wl_surface::WlSurface;
use sctk::reexports::client::{Connection, Proxy, QueueHandle};
use sctk::shm::slot::{Buffer, SlotPool};

use crate::error::{ExternalError, NotSupportedError};
use crate::platform_impl::wayland::state::WinitState;

/// Callback invoked off the Wayland event-loop thread to produce bytes for a requested MIME type.
pub type DragDataProvider = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

/// Optional drag icon displayed under the pointer during a Wayland drag-and-drop session.
#[derive(Debug, Clone)]
pub struct WaylandDragIcon {
    /// Icon width in pixels.
    pub width: u32,
    /// Icon height in pixels.
    pub height: u32,
    /// Horizontal hotspot offset from the top-left corner of the icon.
    pub hotspot_x: i32,
    /// Vertical hotspot offset from the top-left corner of the icon.
    pub hotspot_y: i32,
    /// Non-premultiplied RGBA8888 pixels (`width * height * 4` bytes).
    pub rgba: Vec<u8>,
}

struct ActiveDrag {
    /// Kept alive until `cancelled` or `dnd_finished`. Never clone `DragSource`.
    source: DragSource,
    provider: DragDataProvider,
    icon_surface: Option<WlSurface>,
    _icon_buffer: Option<Buffer>,
}

impl Drop for ActiveDrag {
    fn drop(&mut self) {
        if let Some(surface) = self.icon_surface.take() {
            surface.destroy();
        }
    }
}

/// Shared Wayland outgoing drag-and-drop state owned by `WinitState` and `WindowState`.
pub struct DndState {
    manager: DataDeviceManagerState,
    devices: AHashMap<ObjectId, DataDevice>,
    active_drags: Vec<ActiveDrag>,
}

impl DndState {
    pub fn new(
        globals: &GlobalList,
        queue_handle: &QueueHandle<WinitState>,
        seats: impl IntoIterator<Item = WlSeat>,
    ) -> Result<Self, BindError> {
        let manager = DataDeviceManagerState::bind(globals, queue_handle)?;
        let mut devices = AHashMap::default();
        for seat in seats {
            let device = manager.get_data_device(queue_handle, &seat);
            devices.insert(seat.id(), device);
        }
        Ok(Self { manager, devices, active_drags: Vec::new() })
    }

    pub fn add_seat(&mut self, queue_handle: &QueueHandle<WinitState>, seat: &WlSeat) {
        let device = self.manager.get_data_device(queue_handle, seat);
        self.devices.insert(seat.id(), device);
    }

    pub fn remove_seat(&mut self, seat_id: &ObjectId) {
        let _ = self.devices.remove(seat_id);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_drag(
        &mut self,
        queue_handle: &QueueHandle<WinitState>,
        compositor: &CompositorState,
        shm_pool: &Mutex<SlotPool>,
        seat_id: &ObjectId,
        origin: &WlSurface,
        serial: u32,
        mime_types: Vec<String>,
        provider: DragDataProvider,
        icon: Option<WaylandDragIcon>,
    ) -> Result<(), ExternalError> {
        let Some(device) = self.devices.get(seat_id) else {
            return Err(ExternalError::NotSupported(NotSupportedError::new()));
        };

        if mime_types.is_empty() {
            return Err(ExternalError::Ignored);
        }

        let source =
            self.manager.create_drag_and_drop_source(queue_handle, mime_types, DndAction::Copy);

        let (icon_surface, icon_buffer) =
            create_icon_surface(queue_handle, compositor, shm_pool, icon);

        source.start_drag(device, origin, icon_surface.as_ref(), serial);

        self.active_drags.push(ActiveDrag {
            source,
            provider,
            icon_surface,
            _icon_buffer: icon_buffer,
        });

        Ok(())
    }

    fn provider_for(&self, source: &WlDataSource) -> Option<DragDataProvider> {
        let id = source.id();
        self.active_drags
            .iter()
            .find(|drag| drag.source.inner().id() == id)
            .map(|drag| Arc::clone(&drag.provider))
    }

    fn finish_drag(&mut self, source: &WlDataSource) {
        let id = source.id();
        self.active_drags.retain(|drag| drag.source.inner().id() != id);
    }
}

fn create_icon_surface(
    queue_handle: &QueueHandle<WinitState>,
    compositor: &CompositorState,
    shm_pool: &Mutex<SlotPool>,
    icon: Option<WaylandDragIcon>,
) -> (Option<WlSurface>, Option<Buffer>) {
    let Some(icon) = icon else {
        return (None, None);
    };

    let expected_len = (icon.width as usize).saturating_mul(icon.height as usize).saturating_mul(4);
    if icon.width == 0 || icon.height == 0 || icon.rgba.len() != expected_len {
        return (None, None);
    }

    let Ok(mut pool) = shm_pool.lock() else {
        return (None, None);
    };

    let Ok(width) = i32::try_from(icon.width) else {
        return (None, None);
    };
    let Ok(height) = i32::try_from(icon.height) else {
        return (None, None);
    };
    let Some(stride) = width.checked_mul(4) else {
        return (None, None);
    };
    let Ok((buffer, canvas)) = pool.create_buffer(width, height, stride, Format::Argb8888) else {
        return (None, None);
    };

    // Convert RGBA8888 to premultiplied ARGB8888 (little-endian BGRA byte order).
    for (src, dst) in icon.rgba.chunks_exact(4).zip(canvas.chunks_exact_mut(4)) {
        let a = u32::from(src[3]);
        let r = (u32::from(src[0]) * a + 127) / 255;
        let g = (u32::from(src[1]) * a + 127) / 255;
        let b = (u32::from(src[2]) * a + 127) / 255;
        let pixel = (a << 24) | (r << 16) | (g << 8) | b;
        dst.copy_from_slice(&pixel.to_le_bytes());
    }

    let surface = compositor.create_surface(queue_handle);
    if buffer.attach_to(&surface).is_err() {
        surface.destroy();
        return (None, None);
    }

    if surface.version() >= 5 && (icon.hotspot_x != 0 || icon.hotspot_y != 0) {
        surface.offset(-icon.hotspot_x, -icon.hotspot_y);
    }

    if surface.version() >= 4 {
        surface.damage_buffer(0, 0, width, height);
    } else {
        surface.damage(0, 0, width, height);
    }
    surface.commit();

    (Some(surface), Some(buffer))
}

impl DataDeviceHandler for WinitState {
    fn enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _data_device: &WlDataDevice,
        _x: f64,
        _y: f64,
        _wl_surface: &WlSurface,
    ) {
    }

    fn leave(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _data_device: &WlDataDevice) {}

    fn motion(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _data_device: &WlDataDevice,
        _x: f64,
        _y: f64,
    ) {
    }

    fn selection(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _data_device: &WlDataDevice,
    ) {
    }

    fn drop_performed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _data_device: &WlDataDevice,
    ) {
    }
}

impl DataOfferHandler for WinitState {
    fn source_actions(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _offer: &mut sctk::data_device_manager::data_offer::DragOffer,
        _actions: DndAction,
    ) {
    }

    fn selected_action(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _offer: &mut sctk::data_device_manager::data_offer::DragOffer,
        _actions: DndAction,
    ) {
    }
}

impl DataSourceHandler for WinitState {
    fn accept_mime(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _source: &WlDataSource,
        _mime: Option<String>,
    ) {
    }

    fn send_request(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        source: &WlDataSource,
        mime: String,
        fd: WritePipe,
    ) {
        let provider = self
            .dnd_state
            .as_ref()
            .and_then(|state| state.lock().ok().and_then(|dnd| dnd.provider_for(source)));

        let Some(provider) = provider else {
            return;
        };

        let owned_fd = OwnedFd::from(fd);
        let _ = std::thread::Builder::new().name("wayland-dnd-send".into()).spawn(move || {
            if let Some(bytes) = provider(&mime) {
                // Drop targets such as Chromium/Electron may open the transfer pipe with
                // O_NONBLOCK. Clear it on our write end so `write_all` blocks cleanly instead
                // of failing with `EAGAIN` on payloads larger than the pipe buffer.
                unsafe {
                    let flags = libc::fcntl(owned_fd.as_raw_fd(), libc::F_GETFL);
                    if flags != -1 && (flags & libc::O_NONBLOCK) != 0 {
                        let _ = libc::fcntl(
                            owned_fd.as_raw_fd(),
                            libc::F_SETFL,
                            flags & !libc::O_NONBLOCK,
                        );
                    }
                }
                let mut file = std::fs::File::from(owned_fd);
                let _ = file.write_all(&bytes);
            }
        });
    }

    fn cancelled(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, source: &WlDataSource) {
        if let Some(state) = self.dnd_state.as_ref() {
            if let Ok(mut dnd) = state.lock() {
                dnd.finish_drag(source);
            }
        }
    }

    fn dnd_dropped(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _source: &WlDataSource) {
    }

    fn dnd_finished(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        source: &WlDataSource,
    ) {
        if let Some(state) = self.dnd_state.as_ref() {
            if let Ok(mut dnd) = state.lock() {
                dnd.finish_drag(source);
            }
        }
    }

    fn action(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _source: &WlDataSource,
        _action: DndAction,
    ) {
    }
}

sctk::delegate_data_device!(WinitState);
