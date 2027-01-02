//! A tray icon as an old X11 program makes one, to try veyl-tray by hand: a red
//! square that turns blue with each click. `cargo run -p veyl-tray --example fake_icon`
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::*;
use x11rb::wrapper::ConnectionExt as _;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (x, n) = x11rb::connect(None)?;
    let screen = &x.setup().roots[n];
    let win = x.generate_id()?;
    x.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        win,
        screen.root,
        0,
        0,
        32,
        32,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new()
            .background_pixel(0xff0000)
            .event_mask(EventMask::BUTTON_PRESS | EventMask::EXPOSURE),
    )?;
    x.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        b"Fake icon",
    )?;
    let tray = x
        .intern_atom(false, format!("_NET_SYSTEM_TRAY_S{n}").as_bytes())?
        .reply()?
        .atom;
    let opcode = x
        .intern_atom(false, b"_NET_SYSTEM_TRAY_OPCODE")?
        .reply()?
        .atom;
    let owner = x.get_selection_owner(tray)?.reply()?.owner;
    if owner == x11rb::NONE {
        return Err("no system tray".into());
    }
    let dock = ClientMessageEvent::new(32, owner, opcode, [x11rb::CURRENT_TIME, 0, win, 0, 0]);
    x.send_event(false, owner, EventMask::NO_EVENT, dock)?;
    x.flush()?;
    let mut blue = false;
    loop {
        if let Event::ButtonPress(e) = x.wait_for_event()? {
            println!("button {}", e.detail);
            blue = !blue;
            let colour = if blue { 0x0000ff } else { 0xff0000 };
            x.change_window_attributes(
                win,
                &ChangeWindowAttributesAux::new().background_pixel(colour),
            )?;
            x.clear_area(false, win, 0, 0, 0, 0)?;
            x.flush()?;
        }
    }
}
