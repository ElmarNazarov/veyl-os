//! Keeping every line below the 1 MiB of the protocol.

use serde::Serialize;
use veyl_proto::MAX_MESSAGE_BYTES;

/// Room for a payload, with the envelope and a few identifiers left over.
pub const PAYLOAD_BYTES: usize = MAX_MESSAGE_BYTES - 64 * 1024;
/// The longest text of one message, so that a message always fits a payload.
pub const TEXT_BYTES: usize = PAYLOAD_BYTES - 4096;

pub fn json_len(value: &impl Serialize) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX, |v| v.len())
}

/// How many leading items fit in `budget` bytes, commas included.
pub fn fitting<T: Serialize>(items: &[T], budget: usize) -> usize {
    let mut used = 0usize;
    items
        .iter()
        .take_while(|item| {
            used = used.saturating_add(json_len(item)).saturating_add(1);
            used <= budget
        })
        .count()
}

/// The longest prefix whose JSON form fits in `budget` bytes.
pub fn cut(text: &str, budget: usize) -> &str {
    let mut used = 2;
    for (at, c) in text.char_indices() {
        used += match c {
            '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
            c if (c as u32) < 0x20 => 6,
            c => c.len_utf8(),
        };
        if used > budget {
            return &text[..at];
        }
    }
    text
}
