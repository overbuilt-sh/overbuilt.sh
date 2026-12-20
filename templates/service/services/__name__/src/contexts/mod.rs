//! The service's bounded contexts. Each one owns its model, use cases, tables and
//! routes, and reaches another only through that context's `application`.

pub mod example;
