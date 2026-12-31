//! What veyld and niri have to say and to do.

use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;
use veyl_proto::{PROTOCOL_VERSION, paths};

/// The setting `mouse_gestures`; on if veyld does not say otherwise.
///
/// This asks once and does not subscribe to events: for veyld a subscriber is a desktop
/// that can show questions to the user.
pub fn gestures_wanted() -> bool {
    match setting("mouse_gestures") {
        Ok(value) => value != json!(false),
        Err(e) => {
            eprintln!("veyld does not answer: {e}");
            true
        }
    }
}

fn setting(key: &str) -> io::Result<Value> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").ok_or(io::ErrorKind::NotFound)?;
    let mut answer: Value = ask(
        &paths::user_socket(Path::new(&runtime)),
        &json!({"v": PROTOCOL_VERSION, "id": "1", "method": "state.snapshot", "params": {}}),
    )?;
    Ok(answer["result"]["settings"][key].take())
}

pub fn toggle_overview() {
    let Some(socket) = std::env::var_os("NIRI_SOCKET") else {
        eprintln!("NIRI_SOCKET is not set");
        return;
    };
    let action = json!({"Action": {"ToggleOverview": {}}});
    if let Err(e) = ask(Path::new(&socket), &action) {
        eprintln!("niri does not answer: {e}");
    }
}

/// Sends one line and returns the line that comes back.
fn ask(socket: &Path, question: &Value) -> io::Result<Value> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    stream.write_all(format!("{question}\n").as_bytes())?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    Ok(serde_json::from_str(&line)?)
}
