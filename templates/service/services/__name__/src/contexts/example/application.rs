//! Use cases. They take plain inputs, drive the domain, and talk to storage and
//! other systems only through ports (traits) declared here and implemented in
//! `infrastructure`.

use super::domain::{Greeting, Name, NameError};

pub struct Greeter;

impl Greeter {
    pub fn greet(&self, name: &str) -> Result<Greeting, NameError> {
        Ok(Greeting::for_name(&Name::parse(name)?))
    }
}
