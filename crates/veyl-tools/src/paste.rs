//! Reads the settings that the instructions of tool servers give to copy.

use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use veyl_proto::{ErrorCode, QUERY};

use crate::{Result, problem};

/// One server in the text. It goes back only to the form that the user pasted
/// it into, so that they can look at it before it is added.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Found {
    pub name: String,
    pub command: Vec<String>,
    pub address: Option<String>,
    /// Empty values are for the user to fill in.
    pub secrets: BTreeMap<String, String>,
}

/// Accepts `{"mcpServers": {...}}`, the forms of other programs, a single entry,
/// and a piece without the outer braces.
pub fn parse(text: &str) -> Result<Vec<Found>> {
    let refused =
        |reason, message| problem(ErrorCode::InvalidArgument, "paste", reason, message, "");
    let text = text.trim();
    let text = text.strip_prefix("```").map_or(text, |rest| {
        rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric())
            .trim_end()
            .trim_end_matches('`')
    });
    let text = text.trim().trim_end_matches(',');
    let read = |text: &str| serde_json::from_str::<Map<String, Value>>(text).ok();
    let all = read(text)
        .or_else(|| read(&format!("{{{text}}}")))
        .ok_or_else(|| refused("paste_broken", "the text is not complete JSON"))?;
    let named = |key: &str| all.get(key).and_then(Value::as_object);
    let inner = named("mcpServers")
        .or_else(|| named("mcp_servers"))
        .or_else(|| named("servers"))
        .or_else(|| named("mcp").and_then(|mcp| mcp.get("servers")?.as_object()));
    let found: Vec<Found> = match inner {
        Some(servers) => servers.iter().filter_map(entry).collect(),
        None => match server("", &all) {
            Some(single) => vec![single],
            None => all.iter().filter_map(entry).collect(),
        },
    };
    if found.is_empty() {
        return Err(refused("paste_empty", "the text names no tool server"));
    }
    Ok(found)
}

fn entry((name, value): (&String, &Value)) -> Option<Found> {
    server(name, value.as_object()?)
}

fn server(name: &str, given: &Map<String, Value>) -> Option<Found> {
    let words = |value: Option<&Value>| -> Vec<String> {
        match value {
            Some(Value::String(word)) => vec![word.clone()],
            Some(Value::Array(words)) => words.iter().filter_map(plain).collect(),
            _ => Vec::new(),
        }
    };
    let mut command = words(given.get("command"));
    command.extend(words(given.get("args")));
    let address = ["url", "serverUrl", "httpUrl"]
        .iter()
        .find_map(|key| given.get(*key)?.as_str());
    let (address, values) = match address {
        Some(address) => (Some(address), given.get("headers")),
        None if command.is_empty() => return None,
        None => (None, given.get("env")),
    };
    let mut secrets: BTreeMap<String, String> = values
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(name, value)| Some((name.clone(), without_blanks(&plain(value)?))))
        .collect();
    let address = address.map(|address| match address.split_once('?') {
        Some((address, query)) => {
            secrets.insert(QUERY.into(), without_blanks(query));
            address.to_owned()
        }
        None => address.to_owned(),
    });
    Some(Found {
        name: tidy(name),
        command: if address.is_some() {
            Vec::new()
        } else {
            command
        },
        address,
        secrets,
    })
}

fn plain(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(_) | Value::Bool(_) => Some(value.to_string()),
        _ => None,
    }
}

/// `${KEY}` and `<your key>` stand for something that the user has to enter.
fn without_blanks(value: &str) -> String {
    let mut text = value.to_owned();
    for (open, close) in [("${", '}'), ("<", '>')] {
        while let Some(start) = text.find(open)
            && let Some(length) = text[start..].find(close)
        {
            text.replace_range(start..=start + length, "");
        }
    }
    text
}

/// A name that both agents accept.
fn tidy(name: &str) -> String {
    let words = name.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words
        .join("-")
        .replace("__", "_")
        .chars()
        .take(40)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(name: &str, command: &[&str], address: &str, secrets: &[(&str, &str)]) -> Found {
        Found {
            name: name.into(),
            command: command.iter().map(|word| (*word).into()).collect(),
            address: (!address.is_empty()).then(|| address.into()),
            secrets: secrets
                .iter()
                .map(|(name, value)| ((*name).into(), (*value).into()))
                .collect(),
        }
    }

    #[test]
    fn reads_what_instructions_give_to_copy() {
        let files = found("my-files", &["npx", "-y", "files", "/a b"], "", &[]);
        let git = found("git", &["uvx", "git"], "", &[("KEY", ""), ("PORT", "80")]);
        let web = found(
            "web",
            &[],
            "https://example.com/mcp",
            &[("Authorization", "Bearer "), ("?", "key=")],
        );
        let one = found("", &["uvx", "git"], "", &[]);
        let all = r#"{"mcpServers": {
            "my files!": {"command": "npx", "args": ["-y", "files", "/a b"], "disabled": false},
            "git": {"command": "uvx", "args": ["git"], "env": {"KEY": "${KEY}", "PORT": 80}},
            "web": {"type": "http", "url": "https://example.com/mcp?key=<your key>",
                    "headers": {"Authorization": "Bearer ${input:token}"}}}}"#;
        // Sorted by name, as the map of the JSON reader is.
        let all_three = parse(all).unwrap();
        assert_eq!(all_three.len(), 3);
        assert!([&files, &git, &web].iter().all(|f| all_three.contains(f)));
        for (text, expected) in [
            (
                r#""git": {"command": "uvx", "args": ["git"], "env": {"KEY": "", "PORT": "80"}},"#,
                &git,
            ),
            (
                "```json\n{\"servers\": {\"my files\": {\"command\": [\"npx\", \"-y\", \"files\", \"/a b\"]}}}\n```",
                &files,
            ),
            (r#"{"command": "uvx", "args": ["git"]}"#, &one),
        ] {
            assert_eq!(
                parse(text).as_deref(),
                Ok(std::slice::from_ref(expected)),
                "{text}"
            );
        }
        for (text, reason) in [
            ("npx -y files", "paste_broken"),
            (r#"{"mcpServers": {"git": {"command""#, "paste_broken"),
            (r#"{"mcpServers": {}}"#, "paste_empty"),
            (r#"{"theme": "dark"}"#, "paste_empty"),
        ] {
            let error = parse(text).unwrap_err();
            assert_eq!(error.details.unwrap()["reason"], reason, "{text}");
        }
    }
}
