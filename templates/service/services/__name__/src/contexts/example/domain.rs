//! Pure model: no I/O, no generated types. Invariants live here, so a value that
//! exists is a valid one.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    #[error("a name can't be blank")]
    Blank,
    #[error("a name is at most {max} characters")]
    TooLong { max: usize },
}

impl Name {
    pub const MAX_CHARS: usize = 50;

    pub fn parse(raw: &str) -> Result<Self, NameError> {
        let name = raw.trim();
        if name.is_empty() {
            return Err(NameError::Blank);
        }
        if name.chars().count() > Self::MAX_CHARS {
            return Err(NameError::TooLong { max: Self::MAX_CHARS });
        }
        Ok(Self(name.to_owned()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Greeting(String);

impl Greeting {
    pub fn for_name(name: &Name) -> Self {
        Self(format!("Hello, {}!", name.0))
    }
}

impl fmt::Display for Greeting {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_trimmed_and_bounded() {
        assert_eq!(Name::parse("  Ada "), Ok(Name("Ada".into())));
        assert_eq!(Name::parse("   "), Err(NameError::Blank));
        assert_eq!(Name::parse(&"x".repeat(51)), Err(NameError::TooLong { max: 50 }));
    }

    #[test]
    fn greets_by_name() {
        assert_eq!(Greeting::for_name(&Name::parse("Ada").unwrap()).to_string(), "Hello, Ada!");
    }
}
