//! The edge: implements the trait onekit generated from the contract, maps
//! requests to use cases and results back to contract types. Generated types stop
//! here.

use std::sync::Arc;

use contracts::tasks::v1::server::{ExampleService, ExampleServiceGreetServerError, RequestContext, example_service_router};
use contracts::tasks::v1::types::{GreetRequest, Greeting, ValidationError};

use super::application::Greeter;

pub fn router(greeter: Arc<Greeter>) -> axum::Router {
    example_service_router(Arc::new(Http { greeter }))
}

struct Http {
    greeter: Arc<Greeter>,
}

impl ExampleService for Http {
    async fn greet(&self, _context: RequestContext, request: GreetRequest) -> Result<Greeting, ExampleServiceGreetServerError> {
        let greeting = self.greeter.greet(&request.name).map_err(|error| {
            ExampleServiceGreetServerError::Validation(ValidationError {
                field: "name",
                message: error.to_string(),
            })
        })?;
        Ok(Greeting {
            message: greeting.to_string(),
        })
    }
}
