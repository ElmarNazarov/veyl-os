//! Changes settings through the daemon and puts them back.

use crate::{ActionError, Result, desktop};
use serde_json::{Map, Value};
use std::collections::HashSet;
use veyl_proto::{Display, LightingProfile, Setting, UndoData};

/// Where settings live; implemented by the daemon. `Value::Null` stands for a
/// setting that was never changed: `set` with it restores the default.
pub trait SettingsSink: Send + Sync {
    fn get(&self, key: &str) -> Option<Value>;
    fn set(&self, key: &str, value: &Value) -> Result<()>;
}

pub fn set(sink: &dyn SettingsSink, setting: &Setting) -> Result<Option<UndoData>> {
    check(setting)?;
    let json = serde_json::to_value(setting).expect("a setting always serialises");
    let change = (setting.key().to_owned(), json["value"].clone());
    apply(sink, Map::from_iter([change]))
}

/// The shell writes some of these values into the configuration of the compositor,
/// so nothing passes that could mean more than itself there.
fn check(setting: &Setting) -> Result<()> {
    let (valid, reason) = match setting {
        Setting::DockPinned(ids) => {
            ids.iter().try_for_each(|id| desktop::check_id(id))?;
            (
                ids.len() <= 64 && all_different(ids),
                "the dock takes up to 64 different programs",
            )
        }
        Setting::DockHeight(n) => ((44..=100).contains(n), "the dock is 44 to 100 pixels high"),
        Setting::BarHeight(n) => ((34..=64).contains(n), "the bar is 34 to 64 pixels high"),
        Setting::GlassClarity(n) => (
            n.is_none_or(|n| n <= 100),
            "the clarity of the glass is 0 to 100 percent",
        ),
        Setting::IdleLockMinutes(n) | Setting::IdleScreenOffMinutes(n) => {
            (*n <= 240, "the time is 0 to 240 minutes")
        }
        Setting::NightLightFrom(time) | Setting::NightLightTo(time) => {
            (is_time(time), "the time looks like 21:30")
        }
        Setting::NightLightKelvin(k) => (
            (2500..=6000).contains(k),
            "the colour temperature is 2500 to 6000",
        ),
        Setting::Displays(list) => {
            let names: Vec<_> = list.iter().map(|d| d.name.clone()).collect();
            (
                list.len() <= 16
                    && all_different(&names)
                    && list.iter().all(is_display)
                    && (list.is_empty() || list.iter().any(|d| !d.off)),
                "a screen needs its connector name, a scale of 100 to 300, a mode like 1920x1080@60.000, a rotation in steps of 90, and one has to stay on",
            )
        }
        Setting::KeyboardLayouts(codes) => (
            (1..=4).contains(&codes.len())
                && all_different(codes)
                && codes.iter().all(|c| is_word(c, "_")),
            "choose one to four different layout codes",
        ),
        Setting::LightingProfiles(list) => {
            let names: Vec<_> = list.iter().map(|p| p.name.clone()).collect();
            (
                list.len() <= 32 && all_different(&names) && list.iter().all(is_profile),
                "up to 32 profiles with different names of up to 40 letters; a colour looks like FF8800 and a brightness is 0 to 100",
            )
        }
        Setting::LightingLogin(name) => (
            name.as_deref().is_none_or(|n| is_label(n, 40)),
            "the name of a profile has up to 40 letters",
        ),
        _ => (true, ""),
    };
    if valid {
        Ok(())
    } else {
        Err(ActionError::invalid(reason))
    }
}

fn all_different(values: &[String]) -> bool {
    values.iter().collect::<HashSet<_>>().len() == values.len()
}

fn is_word(text: &str, also: &str) -> bool {
    (1..=64).contains(&text.len())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || also.contains(c))
}

/// Names shown to the user. The shell passes modes to OpenRGB as arguments of their
/// own, so none may look like an option.
fn is_label(text: &str, max: usize) -> bool {
    let length = text.chars().count();
    (1..=max).contains(&length)
        && text.trim() == text
        && !text.starts_with('-')
        && !text.chars().any(char::is_control)
}

fn is_profile(profile: &LightingProfile) -> bool {
    is_label(&profile.name, 40)
        && profile.devices.len() <= 64
        && profile.devices.iter().all(|d| {
            is_label(&d.device, 128)
                && is_label(&d.mode, 40)
                && d.color
                    .as_deref()
                    .is_none_or(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit()))
                && d.brightness.is_none_or(|b| b <= 100)
        })
}

fn is_time(text: &str) -> bool {
    let number = |part: &str| {
        (part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse::<u8>().ok())
            .flatten()
    };
    text.split_once(':')
        .and_then(|(h, m)| Some((number(h)?, number(m)?)))
        .is_some_and(|(h, m)| h < 24 && m < 60)
}

fn is_display(display: &Display) -> bool {
    is_word(&display.name, "-_.")
        && (100..=300).contains(&display.scale)
        && [0, 90, 180, 270].contains(&display.rotation)
        && display.mode.as_deref().is_none_or(|mode| {
            mode.contains('x')
                && mode
                    .chars()
                    .all(|c| c.is_ascii_digit() || "x@.".contains(c))
        })
}

/// Applies all changes or none. Returns no undo data if nothing changed.
pub(crate) fn apply(
    sink: &dyn SettingsSink,
    mut after: Map<String, Value>,
) -> Result<Option<UndoData>> {
    after.retain(|key, value| current(sink, key) != *value);
    if after.is_empty() {
        return Ok(None);
    }
    let before: Map<String, Value> = after
        .keys()
        .map(|key| (key.clone(), current(sink, key)))
        .collect();
    write_all(sink, &after, &before)?;
    Ok(Some(UndoData::RestoreSettings {
        before: before.into(),
        after: after.into(),
    }))
}

pub fn undo(sink: &dyn SettingsSink, before: &Value, after: &Value) -> Result<()> {
    let (Some(before), Some(after)) = (before.as_object(), after.as_object()) else {
        return Err(ActionError::invalid("the undo data is damaged"));
    };
    if !before.keys().eq(after.keys()) {
        return Err(ActionError::invalid("the undo data is damaged"));
    }
    if after
        .iter()
        .any(|(key, value)| current(sink, key) != *value)
    {
        return Err(ActionError::conflict(
            "the setting was changed again since then",
        ));
    }
    write_all(sink, before, after)
}

fn current(sink: &dyn SettingsSink, key: &str) -> Value {
    sink.get(key).unwrap_or(Value::Null)
}

fn write_all(
    sink: &dyn SettingsSink,
    values: &Map<String, Value>,
    old: &Map<String, Value>,
) -> Result<()> {
    for (key, value) in values {
        if let Err(error) = sink.set(key, value) {
            for (key, value) in old {
                if let Err(error) = sink.set(key, value) {
                    tracing::error!(key, %error, "setting could not be put back");
                }
            }
            return Err(error);
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Mutex;
    use veyl_proto::ErrorCode;

    #[derive(Default)]
    pub struct MemorySettings(Mutex<Map<String, Value>>);

    impl SettingsSink for MemorySettings {
        fn get(&self, key: &str) -> Option<Value> {
            self.0.lock().unwrap().get(key).cloned()
        }
        fn set(&self, key: &str, value: &Value) -> Result<()> {
            self.0.lock().unwrap().insert(key.into(), value.clone());
            Ok(())
        }
    }

    #[test]
    fn undo_restores_but_never_overwrites_a_newer_choice() {
        let sink = MemorySettings::default();
        sink.set("dock_autohide", &json!(false)).unwrap();
        let undo_data = set(&sink, &Setting::DockAutohide(true)).unwrap().unwrap();
        let UndoData::RestoreSettings { before, after } = undo_data else {
            panic!("wrong undo data");
        };
        undo(&sink, &before, &after).unwrap();
        assert_eq!(sink.get("dock_autohide"), Some(json!(false)));

        let error = undo(&sink, &before, &after).unwrap_err();
        assert_eq!(error.code, ErrorCode::Conflict);
        assert_eq!(sink.get("dock_autohide"), Some(json!(false)));
    }

    #[test]
    fn hostile_dock_entries_are_refused() {
        let sink = MemorySettings::default();
        let pinned = Setting::DockPinned(vec!["../../etc/passwd".into()]);
        assert!(set(&sink, &pinned).is_err());
        assert_eq!(sink.get("dock_pinned"), None);
    }

    fn lights(name: &str, mode: &str, color: Option<&str>) -> Setting {
        Setting::LightingProfiles(vec![LightingProfile {
            name: name.into(),
            devices: vec![veyl_proto::LightingChoice {
                device: "Gigabyte RGB Fusion 2 USB".into(),
                mode: mode.into(),
                color: color.map(Into::into),
                brightness: Some(80),
            }],
        }])
    }

    #[test]
    fn values_for_the_compositor_cannot_carry_configuration() {
        let display = |name: &str, scale, mode: Option<&str>| {
            Setting::Displays(vec![Display {
                name: name.into(),
                scale,
                mode: mode.map(Into::into),
                position: None,
                rotation: 0,
                off: false,
                main: false,
            }])
        };
        for bad in [
            display("eDP-1\" { off; }", 100, None),
            display("eDP-1", 20, None),
            display("eDP-1", 100, Some("1920x1080\"")),
            Setting::KeyboardLayouts(vec!["us\"".into()]),
            Setting::KeyboardLayouts(vec![]),
            Setting::NightLightFrom("25:00".into()),
            Setting::NightLightTo("+1:00".into()),
            lights("Evening", "--help", Some("FF8800")),
            lights("Evening", "Static", Some("orange")),
            lights("", "Static", None),
            Setting::LightingLogin(Some("a\nb".into())),
        ] {
            assert!(check(&bad).is_err(), "{bad:?}");
        }
        for good in [
            display("eDP-1", 125, Some("1920x1080@60.000")),
            Setting::KeyboardLayouts(vec!["us".into(), "ru".into()]),
            Setting::NightLightFrom("21:30".into()),
            lights("Вечер", "Color Cycle", None),
            lights("Evening", "Static", Some("ff8800")),
            Setting::LightingLogin(None),
        ] {
            assert!(check(&good).is_ok(), "{good:?}");
        }
    }
}
