use crate::ui::Reader;
use anyhow::Result;
use kbvm::{
    lookup::LookupTable,
    xkb::{diagnostic::WriteToLog, Context},
    GroupIndex, Keycode, ModifierMask,
};
use std::{
    fs::File,
    io::{Read, Write},
    os::fd::{AsFd, AsRawFd},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use wayland_client::{
    delegate_noop,
    globals::{registry_queue_init, GlobalListContents},
    protocol::*,
    Connection, Dispatch, QueueHandle, WEnum,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1 as cursor, wp_cursor_shape_manager_v1 as cursors,
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};
type Q = QueueHandle<App>;
struct Slot {
    file: File,
    buffer: wl_buffer::WlBuffer,
    geometry: (i32, i32, i32),
    busy: bool,
}
struct App {
    ui: Reader,
    surface: wl_surface::WlSurface,
    top: xdg_toplevel::XdgToplevel,
    shm: wl_shm::WlShm,
    seat: wl_seat::WlSeat,
    manager: Option<wl_data_device_manager::WlDataDeviceManager>,
    device: Option<wl_data_device::WlDataDevice>,
    cursors: Option<cursors::WpCursorShapeManagerV1>,
    cursor: Option<cursor::WpCursorShapeDeviceV1>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    keys: Option<LookupTable>,
    mods: u32,
    group: u32,
    xy: (i32, i32),
    drag: bool,
    width: i32,
    height: i32,
    scale: i32,
    bpp: i32,
    slots: [Option<Slot>; 2],
    dirty: bool,
    ready: bool,
    pending: bool,
    maximized: bool,
    save: Option<Instant>,
    start: Instant,
    first: bool,
}
pub fn run(ui: Reader) -> Result<()> {
    let start = Instant::now();
    let conn = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<App>(&conn)?;
    let q = &queue.handle();
    let compositor: wl_compositor::WlCompositor = globals.bind(q, 4..=6, ())?;
    let wm: xdg_wm_base::XdgWmBase = globals.bind(q, 1..=6, ())?;
    let surface = compositor.create_surface(q, ());
    let shell = wm.get_xdg_surface(&surface, q, ());
    let top = shell.get_toplevel(q, ());
    top.set_app_id("org.offline.QuranReader.Minimal".into());
    top.set_title("Quran Reader - Minimal".into());
    top.set_min_size(360, 360);
    top.set_maximized();
    let seat = globals.bind(q, 1..=7, ())?;
    let manager: Option<wl_data_device_manager::WlDataDeviceManager> =
        globals.bind(q, 1..=3, ()).ok();
    let device = manager.as_ref().map(|m| m.get_data_device(&seat, q, ()));
    let mut app = App {
        ui,
        surface,
        top,
        shm: globals.bind(q, 1..=1, ())?,
        seat,
        manager,
        device,
        cursors: globals.bind(q, 1..=1, ()).ok(),
        cursor: None,
        keyboard: None,
        pointer: None,
        keys: None,
        mods: 0,
        group: 0,
        xy: (0, 0),
        drag: false,
        width: 1150,
        height: 800,
        scale: 1,
        bpp: 4,
        slots: [None, None],
        dirty: true,
        ready: false,
        pending: false,
        maximized: false,
        save: None,
        start,
        first: true,
    };
    app.surface.commit();
    while !app.ui.quit {
        queue.dispatch_pending(&mut app)?;
        if app.ready && app.dirty && !app.pending {
            app.draw(q)?
        }
        if app.save.is_some_and(|t| t <= Instant::now()) {
            app.ui.save()?;
            app.save = None
        }
        conn.flush()?;
        if app.ui.quit {
            break;
        }
        let Some(read) = queue.prepare_read() else {
            continue;
        };
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
        let midnight = 86400000 - (now + 10800000) % 86400000;
        let timeout = app.save.map_or(midnight, |t| {
            midnight.min(t.saturating_duration_since(Instant::now()).as_millis() + 1)
        });
        let mut fd = libc::pollfd {
            fd: conn.as_fd().as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // The borrowed connection fd and single pollfd live through this call.
        match unsafe { libc::poll(&mut fd, 1, timeout as i32) } {
            -1 => {
                let e = std::io::Error::last_os_error();
                if e.kind() != std::io::ErrorKind::Interrupted {
                    return Err(e.into());
                }
            }
            0 => {
                if timeout == midnight {
                    app.ui.state.refresh();
                    app.dirty = true
                }
            }
            _ => {
                read.read()?;
            }
        }
    }
    app.ui.save()
}
impl App {
    fn changed(&mut self, q: &Q, serial: u32) {
        self.dirty = true;
        self.save = Some(Instant::now() + std::time::Duration::from_millis(350));
        if let (Some(text), Some(manager), Some(device)) =
            (self.ui.copy.take(), &self.manager, &self.device)
        {
            let source = manager.create_data_source::<String, App>(q, text);
            for mime in ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"] {
                source.offer(mime.into())
            }
            device.set_selection(Some(&source), serial);
        }
    }
    fn draw(&mut self, q: &Q) -> Result<()> {
        let Some(index) = self
            .slots
            .iter()
            .position(|s| s.as_ref().is_none_or(|s| !s.busy))
        else {
            return Ok(());
        };
        let (w, h, b) = (self.width * self.scale, self.height * self.scale, self.bpp);
        let len = w
            .checked_mul(h)
            .and_then(|n| n.checked_mul(b))
            .filter(|n| *n > 0)
            .ok_or_else(|| anyhow::anyhow!("invalid surface size"))?;
        let new = self.slots[index]
            .as_ref()
            .is_none_or(|s| s.geometry != (w, h, b));
        if new {
            if let Some(old) = self.slots[index].take() {
                old.buffer.destroy()
            }
            let file = tempfile::tempfile_in(
                std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into()),
            )?;
            file.set_len(len as u64)?;
            let pool = self.shm.create_pool(file.as_fd(), len, q, ());
            let format = if b == 2 {
                wl_shm::Format::Rgb565
            } else {
                wl_shm::Format::Xrgb8888
            };
            let buffer = pool.create_buffer::<usize, App>(0, w, h, w * b, format, q, index);
            pool.destroy();
            self.slots[index] = Some(Slot {
                file,
                buffer,
                geometry: (w, h, b),
                busy: false,
            });
        }
        let slot = self.slots[index].as_mut().unwrap();
        let damage = self.ui.paint(crate::canvas::Frame {
            file: &slot.file,
            width: self.width,
            height: self.height,
            scale: self.scale,
            bpp: b,
            slot: index,
            new,
        })?;
        if self.first && std::env::var_os("QURAN_TIMING").is_some() {
            eprintln!(
                "{}x{} {} bytes per pixel, ready {:?}",
                w,
                h,
                b,
                self.start.elapsed()
            )
        }
        if !damage.is_empty() {
            self.surface.set_buffer_scale(self.scale);
            self.surface.attach(Some(&slot.buffer), 0, 0);
            for (y, h) in damage {
                self.surface.damage(0, y, self.width, h)
            }
            self.surface.frame(q, ());
            self.pending = true;
            slot.busy = true;
        }
        self.surface.commit();
        self.dirty = false;
        Ok(())
    }
}
macro_rules! handler {
    ($ty:ty,$ev:ty,$app:ident,$obj:ident,$event:ident,$q:ident,$body:block) => {
        impl Dispatch<$ty, ()> for App {
            fn event(state: &mut Self, $obj: &$ty, $event: $ev, _: &(), _: &Connection, $q: &Q) {
                let $app = state;
                $body
            }
        }
    };
}
handler!(xdg_wm_base::XdgWmBase, xdg_wm_base::Event, _a, o, e, _q, {
    if let xdg_wm_base::Event::Ping { serial } = e {
        o.pong(serial)
    }
});
handler!(xdg_surface::XdgSurface, xdg_surface::Event, a, o, e, _q, {
    if let xdg_surface::Event::Configure { serial } = e {
        o.ack_configure(serial);
        a.ready = true;
        a.dirty = true
    }
});
handler!(
    xdg_toplevel::XdgToplevel,
    xdg_toplevel::Event,
    a,
    _o,
    e,
    _q,
    {
        match e {
            xdg_toplevel::Event::Close => a.ui.quit = true,
            xdg_toplevel::Event::Configure {
                width,
                height,
                states,
            } => {
                if width > 0 && height > 0 {
                    a.width = width;
                    a.height = height
                } else if a.maximized {
                    a.width = 1150;
                    a.height = 800
                }
                a.maximized = states.as_chunks::<4>().0.contains(&1u32.to_ne_bytes())
            }
            _ => (),
        }
    }
);
handler!(wl_surface::WlSurface, wl_surface::Event, a, _o, e, _q, {
    if let wl_surface::Event::PreferredBufferScale { factor } = e {
        a.scale = factor.clamp(1, 8);
        a.dirty = true
    }
});
handler!(
    wl_callback::WlCallback,
    wl_callback::Event,
    a,
    _o,
    _e,
    _q,
    {
        a.pending = false;
        if a.first {
            a.first = false;
            if std::env::var_os("QURAN_TIMING").is_some() {
                eprintln!("First frame callback {:?}", a.start.elapsed())
            }
        }
    }
);
handler!(wl_shm::WlShm, wl_shm::Event, a, _o, e, _q, {
    if let wl_shm::Event::Format {
        format: WEnum::Value(wl_shm::Format::Rgb565),
    } = e
    {
        a.bpp = 2
    }
});
impl Dispatch<wl_buffer::WlBuffer, usize> for App {
    fn event(
        _state: &mut Self,
        _: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        index: &usize,
        _: &Connection,
        _: &Q,
    ) {
        if let Some(s) = &mut _state.slots[*index] {
            s.busy = false
        }
    }
}
handler!(wl_seat::WlSeat, wl_seat::Event, a, o, e, q, {
    if let wl_seat::Event::Capabilities {
        capabilities: WEnum::Value(c),
    } = e
    {
        if !c.contains(wl_seat::Capability::Keyboard) {
            if let Some(k) = a.keyboard.take() {
                if wayland_client::Proxy::version(&k) >= 3 {
                    k.release()
                }
            }
            a.keys = None;
            a.mods = 0;
        }
        if !c.contains(wl_seat::Capability::Pointer) {
            if let Some(c) = a.cursor.take() {
                c.destroy()
            }
            if let Some(p) = a.pointer.take() {
                if wayland_client::Proxy::version(&p) >= 3 {
                    p.release()
                }
            }
            a.drag = false;
        }
        if c.contains(wl_seat::Capability::Keyboard) && a.keyboard.is_none() {
            a.keyboard = Some(o.get_keyboard(q, ()))
        }
        if c.contains(wl_seat::Capability::Pointer) && a.pointer.is_none() {
            let p = o.get_pointer(q, ());
            a.cursor = a.cursors.as_ref().map(|m| m.get_pointer(&p, q, ()));
            a.pointer = Some(p)
        }
    }
});
handler!(wl_keyboard::WlKeyboard, wl_keyboard::Event, a, _o, e, q, {
    use wl_keyboard::Event::*;
    match e {
        Keymap { fd, size, .. } => {
            let mut bytes = vec![];
            if File::from(fd)
                .take(size.min(4194304) as u64)
                .read_to_end(&mut bytes)
                .is_ok()
            {
                if bytes.last() == Some(&0) {
                    bytes.pop();
                }
                a.keys = Context::default()
                    .keymap_from_bytes(WriteToLog, None, bytes)
                    .ok()
                    .map(|m| m.to_builder().build_lookup_table())
            }
        }
        Modifiers {
            mods_depressed,
            mods_latched,
            mods_locked,
            group,
            ..
        } => {
            a.mods = mods_depressed | mods_latched | mods_locked;
            a.group = group
        }
        Key {
            key,
            state: WEnum::Value(wl_keyboard::KeyState::Pressed),
            serial,
            ..
        } => {
            let ch = a.keys.as_ref().and_then(|k| {
                k.lookup(
                    GroupIndex(a.group),
                    ModifierMask(a.mods),
                    Keycode::from_evdev(key),
                )
                .into_iter()
                .next()?
                .char()
            });
            a.ui.key(key, ch, a.mods & 4 != 0);
            a.changed(q, serial)
        }
        _ => (),
    }
});
handler!(wl_pointer::WlPointer, wl_pointer::Event, a, _o, e, q, {
    use wl_pointer::Event::*;
    match e {
        Enter {
            surface_x,
            surface_y,
            serial,
            ..
        } => {
            a.xy = (surface_x as i32, surface_y as i32);
            if let Some(c) = &a.cursor {
                c.set_shape(serial, cursor::Shape::Default)
            }
        }
        Motion {
            surface_x,
            surface_y,
            ..
        } => {
            a.xy = (surface_x as i32, surface_y as i32);
            if a.drag {
                a.ui.pointer(a.xy.0, a.xy.1, 2);
                a.dirty = true
            }
        }
        Button {
            button: 272,
            serial,
            state,
            ..
        } => {
            let (x, y) = a.xy;
            a.drag = state == WEnum::Value(wl_pointer::ButtonState::Pressed);
            if a.drag && !a.maximized && (x < 4 || y < 4 || x >= a.width - 4 || y >= a.height - 4) {
                use xdg_toplevel::ResizeEdge::*;
                let edge = match (x < 4, x >= a.width - 4, y < 4, y >= a.height - 4) {
                    (true, _, true, _) => TopLeft,
                    (_, true, true, _) => TopRight,
                    (true, _, _, true) => BottomLeft,
                    (_, true, _, true) => BottomRight,
                    (true, ..) => Left,
                    (_, true, ..) => Right,
                    (_, _, true, _) => Top,
                    _ => Bottom,
                };
                a.top.resize(&a.seat, serial, edge);
                a.drag = false
            } else if a.drag && y < 44 && x >= a.width - 72 && x < a.width - 38 {
                if a.maximized {
                    a.top.unset_maximized()
                } else {
                    a.top.set_maximized()
                }
                a.drag = false
            } else if a.drag && y < 44 && x > 48 && x < a.width - 480 {
                a.top._move(&a.seat, serial);
                a.drag = false
            } else {
                a.ui.pointer(x, y, if a.drag { 1 } else { 0 });
                a.changed(q, serial)
            }
        }
        Axis {
            axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
            value,
            ..
        } if value != 0. => {
            a.ui.pointer(a.xy.0, a.xy.1, if value > 0. { 4 } else { -4 });
            a.changed(q, 0)
        }
        _ => (),
    }
});
impl Dispatch<wl_data_source::WlDataSource, String> for App {
    fn event(
        _state: &mut Self,
        o: &wl_data_source::WlDataSource,
        e: wl_data_source::Event,
        text: &String,
        _: &Connection,
        _: &Q,
    ) {
        match e {
            wl_data_source::Event::Send { fd, .. } => {
                let text = text.clone();
                std::thread::spawn(move || {
                    let _ = File::from(fd).write_all(text.as_bytes());
                });
            }
            wl_data_source::Event::Cancelled => o.destroy(),
            _ => (),
        }
    }
}
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for App {
    fn event(
        _state: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &Q,
    ) {
    }
}
impl Dispatch<wl_data_device::WlDataDevice, ()> for App {
    fn event(
        _state: &mut Self,
        _: &wl_data_device::WlDataDevice,
        e: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &Q,
    ) {
        if let wl_data_device::Event::DataOffer { id } = e {
            id.destroy()
        }
    }
    wayland_client::event_created_child!(App,wl_data_device::WlDataDevice,[0=>(wl_data_offer::WlDataOffer,())]);
}
delegate_noop!(App: ignore wl_data_offer::WlDataOffer);
delegate_noop!(App: ignore wl_data_device_manager::WlDataDeviceManager);
delegate_noop!(App: ignore wl_compositor::WlCompositor);
delegate_noop!(App: ignore wl_shm_pool::WlShmPool);
delegate_noop!(App: ignore cursors::WpCursorShapeManagerV1);
delegate_noop!(App: ignore cursor::WpCursorShapeDeviceV1);
