use std::collections::BTreeMap;
use std::fmt;
use veyl_remote::Secret;

/// Secret values by the names of environment variables or headers. They cannot
/// be printed or serialised by accident.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Values(BTreeMap<String, String>);

impl Values {
    pub fn new(values: BTreeMap<String, String>) -> Self {
        Self(values)
    }

    /// As it is kept in the keyring. `None` if there is nothing to keep.
    pub fn to_secret(&self) -> Option<Secret> {
        let text = serde_json::to_string(&self.0).ok()?;
        (!self.0.is_empty()).then(|| Secret::new(text))
    }

    pub fn from_secret(secret: &Secret) -> Self {
        Self(serde_json::from_str(secret.expose()).unwrap_or_default())
    }

    pub fn names(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    pub fn take(&mut self, name: &str) -> Option<String> {
        self.0.remove(name)
    }

    pub fn set(&mut self, name: String, value: String) {
        self.0.insert(name, value);
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(name, value)| (&**name, &**value))
    }

    /// Takes the values out of a text that is going to be shown or kept.
    pub fn hide(&self, text: &str) -> String {
        let words = self.0.values().flat_map(|value| {
            // A server may repeat the token without the word before it.
            [value.as_str(), value.rsplit(' ').next().unwrap_or_default()]
        });
        // Shorter ones are no secrets, and would blank out half of the text.
        let mut words: Vec<_> = words.filter(|word| word.len() >= 4).collect();
        words.sort_by_key(|word| std::cmp::Reverse(word.len()));
        words
            .iter()
            .fold(text.to_owned(), |text, word| text.replace(word, "[hidden]"))
    }
}

impl fmt::Debug for Values {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Values(hidden)")
    }
}
