use serde_json::{Value, json};
use veyl_store::Store;

#[test]
fn settings_are_kept_and_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    {
        let store = Store::open(&path).unwrap();
        assert_eq!(store.get_setting("theme").unwrap(), None);
        store.set_setting("theme", &json!("dark")).unwrap();
        store.set_setting("theme", &json!("light")).unwrap();
        store
            .set_setting("dock_pinned", &json!(["a", "b"]))
            .unwrap();
        store.set_setting("unset", &Value::Null).unwrap();
    }
    let store = Store::open(&path).unwrap();
    assert_eq!(store.get_setting("theme").unwrap(), Some(json!("light")));
    assert_eq!(store.get_setting("unset").unwrap(), Some(Value::Null));
    let all = store.all_settings().unwrap();
    assert_eq!(
        Value::Object(all),
        json!({"theme": "light", "dock_pinned": ["a", "b"], "unset": null})
    );
}
