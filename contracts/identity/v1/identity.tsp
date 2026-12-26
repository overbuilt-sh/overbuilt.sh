import "@typespec/http";
import "@onkt/typespec";

using TypeSpec.Http;

/**
 * Accounts shared by every Overbuilt app, served under /identity/v1.
 *
 * Browsers authenticate with the `ob_session` cookie the sign-in routes set;
 * scripts and agents send `Authorization: Bearer <api token>`. Routes marked
 * `@Onkt.http` set or clear that cookie, so the service handles them by hand.
 */
namespace identity.v1;

/** The signed-in user. */
model Me {
  id: string;
  email: string;
  display_name: string;
  email_verified: boolean;
  has_password: boolean;
  created_at: utcDateTime;
}

/** The request was accepted. Requests that send email answer this whether or not the address has an account. */
model Accepted {
  accepted: boolean;
}

@error
model Unauthorized {
  @statusCode _: 401;
  message: string;
}

@error
model Forbidden {
  @statusCode _: 403;
  message: string;
}

@error
model NotFound {
  @statusCode _: 404;
  message: string;
}

@error
model Conflict {
  @statusCode _: 409;
  message: string;
}

/** A code, link or password that is wrong, expired or already used. */
@error
model Rejected {
  @statusCode _: 422;
  message: string;
}

// Accounts

model SignUp {
  @format("email") @maxLength(254) email: string;
  @minLength(8) @maxLength(128) password: string;
  @minLength(1) @maxLength(80) display_name: string;
}

model SignUpRequest {
  @body account: SignUp;
}

model UpdateProfile {
  @minLength(1) @maxLength(80) display_name: string;
}

model VerifyEmail {
  /** The token from the verification email's link. */
  @Onkt.required token: string;
}

model RequestPasswordReset {
  @format("email") @maxLength(254) email: string;
}

model ResetPassword {
  /** The token from the reset email's link. */
  @Onkt.required token: string;

  @minLength(8) @maxLength(128) password: string;
}

/** Sign-up, profile, email verification and password reset. */
interface Accounts {
  /** Creates an account with a password, sends a verification email, and signs it in. */
  @post
  @route("/accounts")
  @Onkt.http(#{
    contentType: "application/json",
    request: "json",
    response: "json",
  })
  signUp(...SignUpRequest): Me | Conflict;

  @get @route("/me") me(): Me | Unauthorized | Forbidden;
  @patch @route("/me") updateProfile(...UpdateProfile):
    | Me
    | Unauthorized
    | Forbidden;

  /** Confirms the email address from the verification link. Needs no session, so the link works on any device. */
  @post @route("/email-verification") verifyEmail(...VerifyEmail):
    | Me
    | Rejected;

  @post @route("/email-verification/resend") resendVerification():
    | Accepted
    | Unauthorized
    | Forbidden;

  /** Emails a reset link if the address has an account. */
  @post @route("/password-reset") requestPasswordReset(
    ...RequestPasswordReset,
  ): Accepted;

  /** Sets a new password and signs out every session. */
  @post @route("/password-reset/confirm") resetPassword(...ResetPassword):
    | Accepted
    | Rejected;
}

// Sessions

model PasswordSignIn {
  @format("email") @maxLength(254) email: string;
  @Onkt.required @maxLength(128) password: string;
}

model PasswordSignInRequest {
  @body credentials: PasswordSignIn;
}

model RequestEmailCode {
  @format("email") @maxLength(254) email: string;
}

/** Either the emailed code with its address, or the token from the emailed link. */
model EmailCodeSignIn {
  @format("email") @maxLength(254) email?: string;
  @pattern("^[0-9]{6}$") code?: string;
  token?: string;
}

model EmailCodeSignInRequest {
  @body proof: EmailCodeSignIn;
}

model SessionInfo {
  id: string;
  user_agent?: string | null;
  created_at: utcDateTime;
  last_seen_at: utcDateTime;
  expires_at: utcDateTime;

  /** The session making this request. */
  current: boolean;
}

model SessionList {
  sessions: SessionInfo[];
}

/** Signing in and out, and the user's signed-in devices. */
interface Sessions {
  @post
  @route("/sessions/password")
  @Onkt.http(#{
    contentType: "application/json",
    request: "json",
    response: "json",
  })
  signInWithPassword(...PasswordSignInRequest): Me | Unauthorized;

  /** Emails a six-digit code and a sign-in link. An address with no account gets one when it signs in. */
  @post @route("/sessions/email-code") requestEmailCode(
    ...RequestEmailCode,
  ): Accepted;

  @post
  @route("/sessions/email-code/verify")
  @Onkt.http(#{
    contentType: "application/json",
    request: "json",
    response: "json",
  })
  signInWithEmailCode(...EmailCodeSignInRequest): Me | Rejected;

  @delete
  @route("/sessions/current")
  @Onkt.http(#{
    contentType: "application/json",
    request: "none",
    response: "json",
  })
  signOut(): Accepted;

  @get @route("/sessions") listSessions():
    | SessionList
    | Unauthorized
    | Forbidden;
  @delete @route("/sessions/{id}") revokeSession(@path id: string):
    | Accepted
    | Unauthorized
    | Forbidden
    | NotFound;
}

// API tokens

/** Something a token can be allowed to do, such as "tasks.tasks.edit". */
model Permission {
  id: string;
  service: string;
  name: string;
  description: string;
}

model PermissionCatalog {
  permissions: Permission[];
}

/**
 * Permissions and the resources they apply to, like a Cloudflare API token
 * policy. `resources` is `["*"]` for everything, or ids such as
 * "tasks.project:<id>".
 */
model Policy {
  @minItems(1) @maxItems(50) permissions: string[];
  @minItems(1) @maxItems(100) resources: string[];
}

model ApiToken {
  id: string;
  name: string;

  /** The secret's first characters, to recognize it by. */
  prefix: string;

  policies: Policy[];
  created_at: utcDateTime;
  expires_at?: utcDateTime | null;
  last_used_at?: utcDateTime | null;
}

model ApiTokenList {
  tokens: ApiToken[];
}

model CreateApiToken {
  @minLength(1) @maxLength(80) name: string;
  @minItems(1) @maxItems(20) policies: Policy[];
  expires_at?: utcDateTime | null;
}

model CreatedApiToken {
  token: ApiToken;

  /** The token itself. It is shown only once. */
  secret: string;
}

/** API tokens for scripts and agents. Only a signed-in session can manage them. */
interface Tokens {
  @get @route("/permissions") listPermissions(): PermissionCatalog;
  @get @route("/tokens") listTokens(): ApiTokenList | Unauthorized | Forbidden;
  @post @route("/tokens") createToken(...CreateApiToken):
    | CreatedApiToken
    | Unauthorized
    | Forbidden;
  @delete @route("/tokens/{id}") revokeToken(@path id: string):
    | Accepted
    | Unauthorized
    | Forbidden
    | NotFound;
}

// Introspection

model IntrospectRequest {
  /** A session token (the `ob_session` cookie's value) or an API token. */
  @Onkt.required token: string;
}

/** Who a credential belongs to and what it may do. */
model Principal {
  user_id: string;
  email: string;
  display_name: string;
  email_verified: boolean;
  kind: "session" | "api_token";
  credential_id: string;

  /** An API token's name: for one an app got through OAuth, the app's. Absent for sessions. */
  credential_name?: string;

  /** Sessions act as the user and may do everything; API tokens only what their policies allow. */
  full_access: boolean;

  policies: Policy[];
}

model Introspection {
  active: boolean;
  principal?: Principal | null;
}

/** How other services authenticate a request. */
interface Access {
  @post @route("/introspect") introspect(...IntrospectRequest): Introspection;
}

// OAuth: apps such as MCP clients acting for a user, with their consent.
//
// The standard endpoints (metadata at /.well-known/oauth-authorization-server,
// registration, authorize, token and revoke under /oauth) follow RFC 8414,
// RFC 7591, OAuth 2.1 and RFC 7009 and are form-encoded, so they're served by
// hand and documented in services/identity/README.md. What's here is what the
// accounts app's consent and "Connected apps" pages use.

model OAuthClient {
  id: string;
  name: string;

  /** The app's home page, if it gave one. */
  client_uri?: string | null;
}

/** An app asking to act for the user, waiting for their answer. */
model AuthorizationRequest {
  id: string;
  client: OAuthClient;

  /** Where the user goes back to afterwards; its host, to show them. */
  redirect_host: string;

  /** Permissions the app asked for. The user may grant fewer, or others. */
  requested_permissions: string[];

  /** The API the app wants to use, if it said. */
  resource?: string | null;

  expires_at: utcDateTime;
}

model Approval {
  @path id: string;
  @minItems(1) @maxItems(20) policies: Policy[];
}

/** Where to send the browser: back to the app, with an answer. */
model Redirect {
  redirect_to: string;
}

/** An app the user allowed to act for them. */
model Connection {
  id: string;
  client: OAuthClient;
  policies: Policy[];
  created_at: utcDateTime;
  last_used_at?: utcDateTime | null;
}

model ConnectionList {
  connections: Connection[];
}

/** Consent for apps, and the apps connected. Only a signed-in session can use these. */
interface OAuth {
  @get @route("/oauth/requests/{id}") getAuthorization(@path id: string):
    | AuthorizationRequest
    | Unauthorized
    | Forbidden
    | NotFound;
  @post @route("/oauth/requests/{id}/approve") approveAuthorization(
    ...Approval,
  ): Redirect | Unauthorized | Forbidden | NotFound;
  @post @route("/oauth/requests/{id}/deny") denyAuthorization(
    @path id: string,
  ): Redirect | Unauthorized | Forbidden | NotFound;
  @get @route("/connections") listConnections():
    | ConnectionList
    | Unauthorized
    | Forbidden;
  @delete @route("/connections/{id}") revokeConnection(@path id: string):
    | Accepted
    | Unauthorized
    | Forbidden
    | NotFound;
}

// Waitlist

model JoinWaitlist {
  @format("email") @maxLength(254) email: string;
}

model JoinWaitlistRequest {
  @body entry: JoinWaitlist;
}

/** Early access to what Overbuilt builds next. Public: no account needed. */
interface Waitlist {
  /**
   * Adds an address to the waitlist. An address is kept once, in any case; the
   * answer is the same whether or not it was already there, so the list can't
   * be probed.
   */
  @post @route("/waitlist") join(...JoinWaitlistRequest): Accepted;
}

// Billing

/** A sale on a price. Whoever subscribes while it runs keeps paying less. */
model Discount {
  id: string;
  price_id: string;
  percent_off: int32;
  label: string;
  starts_at: utcDateTime;
  ends_at?: utcDateTime | null;
}

/** One way to pay for a plan, in US cents. */
model Price {
  id: string;
  amount_cents: int32;
  interval: "month" | "year" | "once";
  published: boolean;

  /** What it costs today; the same as `amount_cents` unless there's a discount. */
  current_amount_cents: int32;

  /** The discount running now, if any. */
  discount?: Discount | null;
}

model Plan {
  id: string;
  name: string;
  tagline: string;
  highlights: string[];
  entitlements: string[];

  /** Order on the pricing page; a higher plan includes more. */
  position: int32;

  published: boolean;

  /** None for the free plan. */
  prices: Price[];
}

model PlanList {
  plans: Plan[];
}

model Subscription {
  price_id: string;
  interval: "month" | "year" | "once";

  /** As Whop calls it: active, trialing, past_due, completed. */
  status: string;

  /** What each renewal costs. */
  amount_cents?: int32 | null;

  /** When it renews, or ends if it was cancelled. */
  current_period_end?: utcDateTime | null;

  cancel_at_period_end: boolean;

  /** Where to change the card and see receipts. */
  manage_url?: string | null;
}

/** The signed-in person's plan and why they have it. */
model MyPlan {
  plan_id: string;
  plan_name: string;
  entitlements: string[];

  /** The one they pay for. */
  subscription?: Subscription | null;

  /** They were given the plan. */
  granted: boolean;

  /** When that runs out; absent for life. */
  granted_until?: utcDateTime | null;

  /** Whether they may change plans and grants. */
  admin: boolean;
}

model StartCheckout {
  @minLength(1) @maxLength(40) price_id: string;
}

model CheckoutLink {
  url: string;
}

model SetRenewal {
  /** False cancels at the end of what's paid for; true takes that back. */
  renew: boolean;
}

interface Billing {
  /** What's for sale. Public. */
  @get @route("/plans") listPlans(): PlanList;
  @get @route("/plan") myPlan(): MyPlan | Unauthorized | Forbidden;
  @post @route("/plan/checkout") startCheckout(...StartCheckout):
    | CheckoutLink
    | Unauthorized
    | Forbidden
    | NotFound
    | Conflict;
  @post @route("/plan/renewal") setRenewal(...SetRenewal):
    | MyPlan
    | Unauthorized
    | Forbidden
    | NotFound
    | Conflict;
}

model SavePlan {
  @path id: string;
  @minLength(1) @maxLength(40) name: string;
  @minLength(1) @maxLength(200) tagline: string;
  @maxItems(20) highlights: string[];
  @maxItems(20) entitlements: string[];
  position: int32;
  published: boolean;
}

model AddPrice {
  @minLength(2) @maxLength(40) id: string;
  @minLength(2) @maxLength(40) plan_id: string;
  amount_cents: int32;
  interval: "month" | "year" | "once";
  published: boolean;
}

model PublishPrice {
  @path id: string;
  published: boolean;
}

model AddDiscount {
  @minLength(2) @maxLength(40) price_id: string;
  percent_off: int32;
  @minLength(1) @maxLength(60) label: string;

  /** Now, if absent. */
  starts_at?: utcDateTime | null;

  ends_at?: utcDateTime | null;
}

model DiscountList {
  discounts: Discount[];
}

/** A plan someone has without paying. */
model Grant {
  id: string;
  email: string;
  display_name: string;
  plan_id: string;
  note: string;
  granted_at: utcDateTime;

  /** Absent for life. */
  expires_at?: utcDateTime | null;
}

model GrantList {
  grants: Grant[];
}

model AddGrant {
  /** Who gets it; they need an account. */
  @format("email") @maxLength(254) email: string;

  @minLength(2) @maxLength(40) plan_id: string;

  /** Leave out for life. */
  expires_at?: utcDateTime | null;

  @maxLength(200) note: string;
}

/** Changing what's for sale and giving plans away, for billing admins signed in to the app. */
interface BillingAdmin {
  /** Every plan and price, published or not. */
  @get @route("/admin/plans") listAllPlans():
    | PlanList
    | Unauthorized
    | Forbidden;
  @put @route("/admin/plans/{id}") savePlan(...SavePlan):
    | Accepted
    | Unauthorized
    | Forbidden;

  /** A price's amount never changes: add another and unpublish the old one. */
  @post @route("/admin/prices") addPrice(...AddPrice):
    | Accepted
    | Unauthorized
    | Forbidden
    | NotFound
    | Conflict;
  @patch @route("/admin/prices/{id}") publishPrice(...PublishPrice):
    | Accepted
    | Unauthorized
    | Forbidden
    | NotFound;

  /** Running and planned ones. */
  @get @route("/admin/discounts") listDiscounts():
    | DiscountList
    | Unauthorized
    | Forbidden;
  @post @route("/admin/discounts") addDiscount(...AddDiscount):
    | Accepted
    | Unauthorized
    | Forbidden
    | NotFound;

  /** Ends it now. */
  @delete @route("/admin/discounts/{id}") endDiscount(@path id: string):
    | Accepted
    | Unauthorized
    | Forbidden
    | NotFound;
  @get @route("/admin/grants") listGrants():
    | GrantList
    | Unauthorized
    | Forbidden;
  @post @route("/admin/grants") addGrant(...AddGrant):
    | Accepted
    | Unauthorized
    | Forbidden
    | NotFound;
  @delete @route("/admin/grants/{id}") revokeGrant(@path id: string):
    | Accepted
    | Unauthorized
    | Forbidden
    | NotFound;
}
