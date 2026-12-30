use std::fmt;
use std::hint::black_box;
use uuid::Uuid;

/// Proves that a request comes from one particular run.
#[derive(Clone)]
pub struct Token(String);

impl Token {
    /// 244 random bits from the operating system.
    pub fn random() -> Self {
        Self(format!(
            "{}{}",
            Uuid::new_v4().simple(),
            Uuid::new_v4().simple()
        ))
    }

    /// For handing the token to the agent, and nothing else.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Takes the same time wherever the first difference is.
    pub fn matches(&self, given: &str) -> bool {
        let (own, given) = (self.0.as_bytes(), given.as_bytes());
        own.len() == given.len()
            && own
                .iter()
                .zip(given)
                .fold(0u8, |diff, (a, b)| black_box(diff | (a ^ b)))
                == 0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(hidden)")
    }
}
