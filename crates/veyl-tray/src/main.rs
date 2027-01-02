//! The tray icons of X11 programs in the shell's tray.
//!
//! Wine and older X11 programs put their tray icon in a window that a system tray
//! embeds (XEmbed). The shell knows only StatusNotifierItems over D-Bus. This is the
//! X11 system tray: it takes each icon window into a window of its own, which Veyl's
//! xwayland-satellite keeps inside X (image/xwayland-satellite/tray.patch), reads the
//! picture whenever the program draws it, and offers it as a StatusNotifierItem. A
//! click in the shell goes back to the program as a click on its icon window.

mod pixels;

use std::collections::HashMap;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::damage::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{
    AtomEnum, ButtonPressEvent, ClientMessageEvent, ColormapAlloc, ConfigureWindowAux,
    ConnectionExt as _, CreateWindowAux, EventMask, ImageFormat, PropMode, Visualid, Window,
    WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{CURRENT_TIME, NONE};
use zbus::object_server::SignalEmitter;

/// Size of an icon in pixels: twice the size the shell shows it at.
const SIZE: u16 = 32;
/// The class xwayland-satellite keeps inside X.
const CLASS: &[u8] = b"veyl-tray\0veyl-tray\0";
const REQUEST_DOCK: u32 = 0;
const XEMBED_EMBEDDED_NOTIFY: u32 = 0;
const ITEM_PATH: &str = "/StatusNotifierItem";

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        MANAGER,
        UTF8_STRING,
        _NET_WM_NAME,
        _NET_SYSTEM_TRAY_OPCODE,
        _NET_SYSTEM_TRAY_ORIENTATION,
        _NET_SYSTEM_TRAY_VISUAL,
        _XEMBED,
    }
}

type Fail = Box<dyn std::error::Error>;
/// Width, height and ARGB bytes of one size of an icon.
type Pixmap = (i32, i32, Vec<u8>);

/// One icon of a program, offered on its own D-Bus connection: when the icon goes,
/// closing the connection takes the item out of the shell's tray.
struct Docked {
    container: Window,
    damage: damage::Damage,
    bus: zbus::blocking::Connection,
    picture: Arc<Mutex<Vec<u8>>>,
}

struct Item {
    x: Arc<RustConnection>,
    root: Window,
    icon: Window,
    title: String,
    picture: Arc<Mutex<Vec<u8>>>,
}

impl Item {
    /// A press and a release of `button` in the middle of the icon window.
    fn click(&self, button: u8) {
        let mask = 1u16 << (7 + button);
        for (kind, state) in [
            (x11rb::protocol::xproto::BUTTON_PRESS_EVENT, 0),
            (x11rb::protocol::xproto::BUTTON_RELEASE_EVENT, mask),
        ] {
            let event = ButtonPressEvent {
                response_type: kind,
                detail: button,
                sequence: 0,
                time: CURRENT_TIME,
                root: self.root,
                event: self.icon,
                child: NONE,
                root_x: 0,
                root_y: 0,
                event_x: (SIZE / 2) as i16,
                event_y: (SIZE / 2) as i16,
                state: state.into(),
                same_screen: true,
            };
            let mask = if kind == x11rb::protocol::xproto::BUTTON_PRESS_EVENT {
                EventMask::BUTTON_PRESS
            } else {
                EventMask::BUTTON_RELEASE
            };
            let _ = self.x.send_event(false, self.icon, mask, event);
        }
        let _ = self.x.flush();
    }
}

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }
    #[zbus(property)]
    fn id(&self) -> String {
        format!("veyl-tray-{}", self.icon)
    }
    #[zbus(property)]
    fn title(&self) -> &str {
        &self.title
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }
    #[zbus(property)]
    fn icon_name(&self) -> &str {
        ""
    }
    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<Pixmap> {
        let picture = self.picture.lock().expect("never poisoned").clone();
        if picture.is_empty() {
            return Vec::new();
        }
        vec![(SIZE.into(), SIZE.into(), picture)]
    }
    #[zbus(property)]
    fn tool_tip(&self) -> (String, Vec<Pixmap>, String, String) {
        (String::new(), Vec::new(), self.title.clone(), String::new())
    }
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    fn activate(&self, _x: i32, _y: i32) {
        self.click(1);
    }
    /// The shell asks for this with the right button when an item has no menu of
    /// its own: an X11 program opens its menu on a right click.
    fn secondary_activate(&self, _x: i32, _y: i32) {
        self.click(3);
    }
    fn context_menu(&self, _x: i32, _y: i32) {
        self.click(3);
    }
    fn scroll(&self, _delta: i32, _orientation: &str) {}

    #[zbus(signal)]
    async fn new_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

fn register(bus: &zbus::blocking::Connection) -> zbus::Result<()> {
    let name = bus.unique_name().map(|n| n.to_string()).unwrap_or_default();
    bus.call_method(
        Some("org.kde.StatusNotifierWatcher"),
        "/StatusNotifierWatcher",
        Some("org.kde.StatusNotifierWatcher"),
        "RegisterStatusNotifierItem",
        &(name,),
    )?;
    Ok(())
}

struct Tray {
    x: Arc<RustConnection>,
    atoms: Atoms,
    root: Window,
    visual: Visualid,
    depth: u8,
    colormap: u32,
    docked: Arc<Mutex<HashMap<Window, Docked>>>,
}

impl Tray {
    fn title(&self, window: Window) -> String {
        let text = |property, kind| {
            self.x
                .get_property(false, window, property, kind, 0, 256)
                .ok()
                .and_then(|c| c.reply().ok())
                .map(|r| {
                    String::from_utf8_lossy(&r.value)
                        .trim_end_matches('\0')
                        .to_owned()
                })
                .filter(|t| !t.is_empty())
        };
        text(self.atoms._NET_WM_NAME, self.atoms.UTF8_STRING)
            .or_else(|| text(AtomEnum::WM_NAME.into(), AtomEnum::STRING.into()))
            .or_else(|| {
                text(AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into())
                    .and_then(|c| c.split('\0').next().map(str::to_owned))
            })
            .unwrap_or_else(|| "Tray icon".into())
    }

    fn dock(&self, icon: Window) -> Result<(), Fail> {
        if self
            .docked
            .lock()
            .expect("never poisoned")
            .contains_key(&icon)
        {
            return Ok(());
        }
        let x = &*self.x;
        let container = x.generate_id()?;
        x.create_window(
            self.depth,
            container,
            self.root,
            0,
            0,
            SIZE,
            SIZE,
            0,
            WindowClass::INPUT_OUTPUT,
            self.visual,
            &CreateWindowAux::new()
                .background_pixel(0)
                .border_pixel(0)
                .colormap(self.colormap)
                .override_redirect(1),
        )?;
        x.change_property8(
            PropMode::REPLACE,
            container,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            CLASS,
        )?;
        x.change_window_attributes(
            icon,
            &x11rb::protocol::xproto::ChangeWindowAttributesAux::new()
                .event_mask(EventMask::STRUCTURE_NOTIFY | EventMask::PROPERTY_CHANGE),
        )?;
        x.reparent_window(icon, container, 0, 0)?;
        x.configure_window(
            icon,
            &ConfigureWindowAux::new()
                .width(u32::from(SIZE))
                .height(u32::from(SIZE)),
        )?;
        x.map_window(container)?;
        x.map_window(icon)?;
        let notify = ClientMessageEvent::new(
            32,
            icon,
            self.atoms._XEMBED,
            [CURRENT_TIME, XEMBED_EMBEDDED_NOTIFY, 0, container, 0],
        );
        x.send_event(false, icon, EventMask::NO_EVENT, notify)?;
        let damage = x.generate_id()?;
        x.damage_create(damage, icon, damage::ReportLevel::NON_EMPTY)?;
        x.flush()?;

        let picture = Arc::new(Mutex::new(Vec::new()));
        let item = Item {
            x: self.x.clone(),
            root: self.root,
            icon,
            title: self.title(icon),
            picture: picture.clone(),
        };
        let bus = zbus::blocking::connection::Builder::session()?
            .serve_at(ITEM_PATH, item)?
            .build()?;
        if let Err(error) = register(&bus) {
            eprintln!("icon {icon:#x} not shown yet: {error}");
        }
        self.docked.lock().expect("never poisoned").insert(
            icon,
            Docked {
                container,
                damage,
                bus,
                picture,
            },
        );
        self.redraw(icon);
        Ok(())
    }

    fn undock(&self, icon: Window) {
        let Some(docked) = self.docked.lock().expect("never poisoned").remove(&icon) else {
            return;
        };
        let _ = self.x.damage_destroy(docked.damage);
        let _ = self.x.destroy_window(docked.container);
        let _ = self.x.flush();
        // Dropping the connection takes the item out of the tray.
        drop(docked.bus);
    }

    /// Reads the picture of the icon and tells the shell when it changed.
    fn redraw(&self, icon: Window) {
        let Ok(reply) = self
            .x
            .get_image(ImageFormat::Z_PIXMAP, icon, 0, 0, SIZE, SIZE, !0)
            .map_err(Fail::from)
            .and_then(|c| c.reply().map_err(Fail::from))
        else {
            return;
        };
        let picture = pixels::argb(&reply.data, reply.depth);
        let docked = self.docked.lock().expect("never poisoned");
        let Some(item) = docked.get(&icon) else {
            return;
        };
        {
            let mut old = item.picture.lock().expect("never poisoned");
            if *old == picture {
                return;
            }
            *old = picture;
        }
        if let Ok(iface) = item.bus.object_server().interface::<_, Item>(ITEM_PATH) {
            let _ = zbus::block_on(Item::new_icon(iface.signal_emitter()));
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("veyl-tray: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Fail> {
    let (x, screen_num) = RustConnection::connect(None)?;
    let x = Arc::new(x);
    let atoms = Atoms::new(&*x)?.reply()?;
    x.damage_query_version(1, 1)?.reply()?;
    let screen = &x.setup().roots[screen_num];
    let root = screen.root;
    // Icons with transparency: a visual of 32 bits, offered to the programs.
    let (depth, visual) = screen
        .allowed_depths
        .iter()
        .filter(|d| d.depth == 32)
        .flat_map(|d| d.visuals.iter().map(move |v| (d.depth, v.visual_id)))
        .next()
        .unwrap_or((screen.root_depth, screen.root_visual));
    let colormap = x.generate_id()?;
    x.create_colormap(ColormapAlloc::NONE, colormap, root, visual)?;

    // The system tray is the owner of this selection.
    let owner = x.generate_id()?;
    x.create_window(
        0,
        owner,
        root,
        -1,
        -1,
        1,
        1,
        0,
        WindowClass::INPUT_ONLY,
        0,
        &CreateWindowAux::new(),
    )?;
    x.change_property32(
        PropMode::REPLACE,
        owner,
        atoms._NET_SYSTEM_TRAY_ORIENTATION,
        AtomEnum::CARDINAL,
        &[0],
    )?;
    x.change_property32(
        PropMode::REPLACE,
        owner,
        atoms._NET_SYSTEM_TRAY_VISUAL,
        AtomEnum::VISUALID,
        &[visual],
    )?;
    let selection = x
        .intern_atom(false, format!("_NET_SYSTEM_TRAY_S{screen_num}").as_bytes())?
        .reply()?
        .atom;
    x.set_selection_owner(owner, selection, CURRENT_TIME)?;
    if x.get_selection_owner(selection)?.reply()?.owner != owner {
        return Err("another system tray is running".into());
    }
    let manager = ClientMessageEvent::new(
        32,
        root,
        atoms.MANAGER,
        [CURRENT_TIME, selection, owner, 0, 0],
    );
    x.send_event(false, root, EventMask::STRUCTURE_NOTIFY, manager)?;
    x.flush()?;

    let tray = Tray {
        x: x.clone(),
        atoms,
        root,
        visual,
        depth,
        colormap,
        docked: Arc::default(),
    };
    watch_the_shell(tray.docked.clone());

    loop {
        match x.wait_for_event()? {
            Event::ClientMessage(e) if e.type_ == atoms._NET_SYSTEM_TRAY_OPCODE => {
                let data = e.data.as_data32();
                if data[1] == REQUEST_DOCK
                    && let Err(error) = tray.dock(data[2])
                {
                    eprintln!("icon {:#x} not taken: {error}", data[2]);
                    tray.undock(data[2]);
                }
            }
            Event::DamageNotify(e) => {
                let _ = x.damage_subtract(e.damage, NONE, NONE);
                tray.redraw(e.drawable);
            }
            Event::DestroyNotify(e) => tray.undock(e.window),
            Event::ReparentNotify(e) => {
                let ours = tray
                    .docked
                    .lock()
                    .expect("never poisoned")
                    .get(&e.window)
                    .map(|d| d.container);
                if ours.is_some_and(|c| c != e.parent) {
                    tray.undock(e.window);
                }
            }
            Event::SelectionClear(e) if e.selection == selection => {
                return Err("another system tray took over".into());
            }
            _ => {}
        }
    }
}

/// The shell's tray may start after this or start again: each time it appears,
/// every icon is offered again.
fn watch_the_shell(docked: Arc<Mutex<HashMap<Window, Docked>>>) {
    std::thread::spawn(move || -> zbus::Result<()> {
        let bus = zbus::blocking::Connection::session()?;
        let proxy = zbus::blocking::fdo::DBusProxy::new(&bus)?;
        for change in
            proxy.receive_name_owner_changed_with_args(&[(0, "org.kde.StatusNotifierWatcher")])?
        {
            let args = change.args()?;
            if args.new_owner().is_some() {
                for item in docked.lock().expect("never poisoned").values() {
                    let _ = register(&item.bus);
                }
            }
        }
        Ok(())
    });
}
