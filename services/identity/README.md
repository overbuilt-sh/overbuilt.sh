# identity

Accounts shared by every Overbuilt app (sso.overbuilt.sh): sign-up, sign-in with a password or an emailed code or link, email verification, password reset, sessions, scoped API tokens, and OAuth 2.1 for apps such as MCP clients. Other services authenticate requests by asking it who a token belongs to.

The API is defined in [`contracts/identity/v1`](../../contracts/identity/v1) and served under `/identity/v1`.

## Contexts

- `accounts`: users, passwords (argon2id), and emailed proofs: verification links, sign-in codes and links, password resets.
- `sessions`: signed-in browsers and devices, and the routes that sign in and out.
- `tokens`: API tokens and the permission catalog. A token holds policies like a Cloudflare API token's: permissions, on every resource (`*`) or listed ones (`tasks.project:<id>`), with an optional expiry.

- `oauth`: apps acting for a user with their consent. It covers registration, authorization with PKCE, rotating refresh tokens, and the user's connected apps. An app's access tokens are API tokens tied to its grant.

- `billing`: plans, prices, discounts, and who has what, by paying through Whop or by being given it. Without `WHOP_API_KEY` nothing can be bought and the rest works; with it, `WHOP_ACCOUNT_ID`, `WHOP_PRODUCT_ID` and `WHOP_WEBHOOK_SECRET` are required. Whop's webhook goes to `/identity/v1/billing/whop` with the `membership.*` and `payment.*` events. Locally it uses Whop's sandbox.

`src/auth.rs` sits across them: it turns a request's cookie or bearer token into a principal, and serves `POST /introspect` for other services.

Each context lives in `src/contexts/<context>/` with `domain`, `application`, `infrastructure` and `interface` layers; see the repository's `AGENTS.md`.

## Credentials

| | Looks like | Where | Lifetime |
| --- | --- | --- | --- |
| Session | `obs_…` | `ob_session` cookie: HttpOnly, SameSite=Lax, Secure outside local | 30 days, sliding |
| API token | `obt_…` | `Authorization: Bearer` | Until revoked or its expiry |
| Emailed link | `obl_…` | `?token=` in the SSO app's URL | 15 min (sign-in), 1 h (reset), 3 days (verify) |

Only SHA-256 hashes of these are stored. Sign-in codes are six digits, work once, and stop after five wrong guesses. The same address gets at most one email of a kind a minute.

Sessions act as their user with full access. API tokens can't manage tokens or sessions, and get only what their policies grant.

The cookie, sign-in and sign-out routes (`POST /accounts`, `POST /sessions/password`, `POST /sessions/email-code/verify`, `DELETE /sessions/current`) are marked `@Onkt.http` in the contract: onekit's server ignores response headers, so they're mounted by hand with the generated types. The TypeScript client still gets typed methods for them.

## OAuth

How MCP clients (Claude, Cursor, ...) connect. The issuer is the API's origin (`API_URL`).

1. The client finds the authorization server: from a resource's `WWW-Authenticate` header and its protected-resource metadata (tasks serves both), then `GET /.well-known/oauth-authorization-server` (RFC 8414).
2. It registers itself: `POST /identity/v1/oauth/register` (RFC 7591).
   - Every client is public (`token_endpoint_auth_method: none`) and must use PKCE with S256.
   - Redirect URIs must be https, http on a loopback host (any port matches, per RFC 8252), or an app's own scheme.
3. It sends the browser to `GET /identity/v1/oauth/authorize`.
   - A valid request is parked for 15 minutes, and the browser goes to the SSO app's `/oauth/consent?request=obq_…`.
   - Errors go back to the app's redirect URI, unless that URI is the problem; then they're shown here.
4. On the consent page, the signed-in user sees the app and what it asked for (`scope` is permission ids). They choose policies, exactly like an API token's, and approve or deny.
   - Approving sends the browser back with a code (`oba_…`, one minute, once) plus `state` and `iss`.
   - Approving again replaces the app's earlier connection.
5. The client exchanges the code at `POST /identity/v1/oauth/token`.
   - It gets an access token (`obt_…`, an API token, one hour) and a refresh token (`obr_…`, 30 days).
   - Refresh tokens rotate. Using one twice, or a code twice, revokes the whole connection, since it was likely stolen.
6. `POST /identity/v1/oauth/revoke` (RFC 7009) gives a token up. Users disconnect apps under "Connected apps" in the SSO app (`GET`/`DELETE /identity/v1/connections`).

These standard endpoints are form-encoded, so they're served by hand. The consent and connections routes are in the contract (`interface OAuth`).

## Configuration

Every setting is read from `IDENTITY_<SETTING>`, then `<SETTING>`.

| Variable | Default | |
| --- | --- | --- |
| `IDENTITY_DATABASE_URL` | required | Postgres |
| `IDENTITY_PORT` | `7100` | Listen port |
| `IDENTITY_PUBLIC_URL` | `http://localhost:5173` locally, else required | The SSO web app; emailed links point here |
| `API_URL` | `http://localhost:<port>` locally, else required | Where clients reach the API; the OAuth issuer |
| `RESEND_API_KEY` | required outside local | Sends email through Resend, for every service. Unset locally, email is logged instead |
| `IDENTITY_MAIL_FROM` | `Overbuilt <accounts@overbuilt.sh>` | Sender |
| `IDENTITY_COOKIE_DOMAIN` | unset (host-only) | `.overbuilt.sh` to share the session across apps |
| `APP_ENV` | production | `local` for development |

## Develop

```bash
make dev SERVICE=identity   # Postgres, contracts, migrations, then the server on :7100
make test SERVICE=identity
```

Without a Resend key, emails are printed to the log, so sign-in codes and links are in the server output. To send real email locally, put `RESEND_API_KEY=re_...` in the repository's gitignored `.env`. Only `make dev` and `make run` load it, so tests never send email.
