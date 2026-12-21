//! Someone who asked to hear first about what Overbuilt builds next.

use chrono::{DateTime, Utc};

pub use crate::kernel::{Email, InvalidEmail};

/// A place on the waitlist. The address is normalized by `Email`, so the same
/// person in another case is the same entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub email: Email,
    pub joined_at: DateTime<Utc>,
}

impl Entry {
    pub fn new(raw_email: &str, now: DateTime<Utc>) -> Result<Self, InvalidEmail> {
        Ok(Self {
            email: Email::parse(raw_email)?,
            joined_at: now,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_address_in_any_case_is_one_entry() {
        let now = Utc::now();
        assert_eq!(
            Entry::new(" Ada@Example.com", now).unwrap().email,
            Entry::new("ada@example.COM ", now).unwrap().email
        );
    }

    #[test]
    fn rejects_what_isnt_an_address() {
        assert_eq!(Entry::new("not-an-email", Utc::now()), Err(InvalidEmail));
    }
}
