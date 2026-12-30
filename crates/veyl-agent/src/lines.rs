//! Reads lines without ever holding more than a limit in memory.

use std::io;
use tokio::io::{AsyncBufRead, AsyncBufReadExt};

pub(crate) struct Lines<R> {
    input: R,
    limit: usize,
    line: Vec<u8>,
    too_long: bool,
}

impl<R: AsyncBufRead + Unpin> Lines<R> {
    pub fn new(input: R, limit: usize) -> Self {
        Self {
            input,
            limit,
            line: Vec::new(),
            too_long: false,
        }
    }

    /// The next line without its line break, or `None` at the end. Lines over
    /// the limit are skipped. Dropping the future loses nothing.
    pub async fn next(&mut self) -> io::Result<Option<Vec<u8>>> {
        loop {
            let chunk = self.input.fill_buf().await?;
            let at_eof = chunk.is_empty();
            let line_break = chunk.iter().position(|b| *b == b'\n');
            let part = &chunk[..line_break.unwrap_or(chunk.len())];
            if self.line.len() + part.len() > self.limit {
                self.too_long = true;
                self.line = Vec::new();
            } else if !self.too_long {
                self.line.extend_from_slice(part);
            }
            let used = part.len() + usize::from(line_break.is_some());
            self.input.consume(used);
            if line_break.is_none() && !at_eof {
                continue;
            }
            let line = std::mem::take(&mut self.line);
            if std::mem::take(&mut self.too_long) {
                tracing::warn!(
                    limit = self.limit,
                    "skipped a too long line of agent output"
                );
            } else if !at_eof || !line.is_empty() {
                return Ok(Some(line));
            }
            if at_eof {
                return Ok(None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::BufReader;

    #[tokio::test]
    async fn splits_lines_and_skips_long_ones() {
        let input = &b"12345\n123456\n\n1234567890\nlast"[..];
        let mut lines = Lines::new(BufReader::with_capacity(3, input), 5);
        let mut all = Vec::new();
        while let Some(line) = lines.next().await.unwrap() {
            all.push(String::from_utf8(line).unwrap());
        }
        assert_eq!(all, ["12345", "", "last"]);
    }
}
