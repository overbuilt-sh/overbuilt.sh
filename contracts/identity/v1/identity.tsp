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

// Stats

/** How many on one UTC day. */
model DayCount {
  /** YYYY-MM-DD */
  day: string;

  count: int32;
}

/** Totals only: nothing here says who anyone is. */
model AccountStats {
  users: int32;
  verified_users: int32;

  /** People seen in the last day, in a browser or through an app or token. */
  active_today: int32;

  /** The same, over the last 7 days. */
  active_this_week: int32;

  waitlist: int32;

  /** Apps people have connected and not disconnected. */
  connected_apps: int32;

  /** New accounts a day over the last 30 days, oldest first. */
  signups: DayCount[];

  /** New waitlist entries a day over the last 30 days, oldest first. */
  waitlist_joins: DayCount[];
}

/** For whoever runs the platform, opened with the stats key (`Authorization: Bearer <key>`), not an account. */
interface Stats {
  @get @route("/stats") read(): AccountStats | Unauthorized;
}
