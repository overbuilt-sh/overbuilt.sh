import "@typespec/http";
import "@onkt/typespec";

using TypeSpec.Http;

/**
 * __name__'s API, served under /__name__/v1. Give each bounded context its own
 * interface, so each gets its own generated trait and router.
 */
namespace __name__.v1;

/** A greeting. The example context's only model: replace it with real ones. */
model Greeting {
  message: string;
}

model GreetRequest {
  @query
  @Onkt.required
  @minLength(1)
  @maxLength(50)
  name: string;
}

/** The example context. Delete it once the service has a real one. */
interface ExampleService {
  @get @route("/example/greeting") greet(...GreetRequest): Greeting;
}
