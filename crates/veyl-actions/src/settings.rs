//! Changes settings through the daemon and puts them back.

use crate::{ActionError, Result, desktop};
use serde_json::{Map, Value};
use std::collections::HashSet;
use veyl_proto::{Setting, UndoData};

/// Where settings live; implemented by the daemon. `Value::Null` stands for a
/// setting that was never changed: `set` with it restores the default.
pub trait SettingsSink: Send + Sync {
    fn get(&self, key: &str) -> Option<Value>;
    fn set(&self, key: &str, value: &Value) -> Result<()>;
}

pub fn set(sink: &dyn SettingsSink, setting: &Setting) -> Result<Option<UndoData>> {
    if let Setting::DockPinned(ids) = setting {
        let unique: HashSet<_> = ids.iter().collect();
        if ids.len() > 64 || unique.len() != ids.len() {
            return Err(ActionError::invalid(
                "the dock takes up to 64 different programs",
            ));
        }
        ids.iter().try_for_each(|id| desktop::check_id(id))?;
    }
    let json = serde_json::to_value(setting).expect("a setting always serialises");
    let change = (setting.key().to_owned(), json["value"].clone());
    apply(sink, Map::from_iter([change]))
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
}
