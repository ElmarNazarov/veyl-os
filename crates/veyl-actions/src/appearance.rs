//! Theme, accent colour, glass level and wallpaper.

use crate::{ActionError, Result, SettingsSink, settings};
use rustix::fs::OFlags;
use serde_json::{Map, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};
use veyl_proto::{AppearanceArgs, UndoData};

pub fn set(sink: &dyn SettingsSink, args: &AppearanceArgs) -> Result<Option<UndoData>> {
    let mut args = args.clone();
    if let Some(accent) = &args.accent {
        let digits = accent.strip_prefix('#').unwrap_or_default();
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ActionError::invalid("the accent colour must be #RRGGBB"));
        }
    }
    if let Some(wallpaper) = args.wallpaper.as_mut().filter(|w| *w != "default") {
        *wallpaper = check_image(wallpaper)?;
    }
    let Ok(Value::Object(changes)) = serde_json::to_value(&args) else {
        unreachable!("appearance arguments always serialise to an object");
    };
    if changes.is_empty() {
        return Err(ActionError::invalid("nothing to change"));
    }
    settings::apply(sink, Map::from_iter(changes))
}

/// Opens a regular file. Never blocks, even if the path names a pipe.
pub(crate) fn open_regular(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(OFlags::NONBLOCK.bits() as i32)
        .open(path)?;
    if file.metadata()?.is_file() {
        Ok(file)
    } else {
        Err(io::Error::other("not a regular file"))
    }
}

fn check_image(path: &str) -> Result<String> {
    // One message for all cases, so the answer says nothing about other files.
    let refused = || {
        ActionError::invalid(
            "the wallpaper must be a PNG, JPEG or WebP picture or an MP4 or WebM video",
        )
    };
    if !Path::new(path).is_absolute() || path.contains(char::is_control) {
        return Err(refused());
    }
    let real = fs::canonicalize(path).map_err(|_| refused())?;
    let file = open_regular(&real).map_err(|_| refused())?;
    let mut head = Vec::new();
    file.take(12)
        .read_to_end(&mut head)
        .map_err(|_| refused())?;
    let known = head.starts_with(b"\x89PNG\r\n\x1a\n")
        || head.starts_with(b"\xff\xd8\xff")
        || (head.starts_with(b"RIFF") && head.ends_with(b"WEBP"))
        || head.get(4..8) == Some(b"ftyp")
        || head.starts_with(b"\x1a\x45\xdf\xa3");
    match real.to_str() {
        Some(real) if known && !real.contains(char::is_control) => Ok(real.to_owned()),
        _ => Err(refused()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::tests::MemorySettings;
    use serde_json::json;

    #[test]
    fn accepts_a_real_image_and_refuses_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("a.png");
        let text = dir.path().join("text.png");
        fs::write(&image, b"\x89PNG\r\n\x1a\nrest").unwrap();
        fs::write(&text, b"secret").unwrap();
        let sink = MemorySettings::default();
        let wallpaper = |path: &Path| AppearanceArgs {
            wallpaper: Some(path.to_str().unwrap().into()),
            ..Default::default()
        };
        for path in [
            &text,
            dir.path(),
            Path::new("a.png"),
            Path::new("/dev/zero"),
        ] {
            assert!(set(&sink, &wallpaper(path)).is_err(), "{path:?}");
        }
        for accent in ["red", "#12345", "#12345g", "#123456;", "#12345é"] {
            let args = AppearanceArgs {
                accent: Some(accent.into()),
                ..Default::default()
            };
            assert!(set(&sink, &args).is_err(), "{accent}");
        }
        assert_eq!(sink.get("wallpaper"), None);
        set(&sink, &wallpaper(&image)).unwrap();
        let real = fs::canonicalize(&image).unwrap();
        assert_eq!(sink.get("wallpaper"), Some(json!(real)));
        let video = dir.path().join("a.mp4");
        fs::write(&video, b"\0\0\0\x20ftypisom").unwrap();
        set(&sink, &wallpaper(&video)).unwrap();
    }
}
