use crate::kernel::UserId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: UserId,
    pub display_name: String,
    pub email: String,
}

impl Person {
    /// Someone tasks has no record of, e.g. a member who never made a request.
    pub fn unknown(id: UserId) -> Self {
        Self {
            id,
            display_name: "Unknown".into(),
            email: String::new(),
        }
    }
}
