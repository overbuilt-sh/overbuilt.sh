# identity

Accounts shared by every Overbuilt app (accounts.overbuilt.sh): sign-up, sign-in with a password or an emailed code or link, email verification, password reset, sessions, and scoped API tokens. Other services authenticate requests by asking it who a token belongs to.

The API is defined in [`contracts/identity/v1`](../../contracts/identity/v1) and served under `/identity/v1`.

## Contexts

- `accounts`: users, passwords (argon2id), and emailed proofs: verification links, sign-in codes and links, password resets.
- `sessions`: signed-in browsers and devices, and the routes that sign in and out.
- `tokens`: API tokens and the permission catalog. A token holds policies like a Cloudflare API token's: permissions, on every resource (`*`) or listed ones (`tasks.project:<id>`), with an optional expiry.

`src/auth.rs` sits across them: it turns a request's cookie or bearer token into a principal, and serves `POST /introspect` for other services.

Each context lives in `src/contexts/<context>/` with `domain`, `application`, `infrastructure` and `interface` layers; see the repository's `AGENTS.md`.

## Credentials

| | Looks like | Where | Lifetime |
| --- | --- | --- | --- |
| Session | `obs_…` | `ob_session` cookie: HttpOnly, SameSite=Lax, Secure outside local | 30 days, sliding |
| API token | `obt_…` | `Authorization: Bearer` | Until revoked or its expiry |
| Emailed link | `obl_…` | `?token=` in the accounts app's URL | 15 min (sign-in), 1 h (reset), 3 days (verify) |

Only SHA-256 hashes of these are stored. Sign-in codes are six digits, work once, and stop after five wrong guesses. The same address gets at most one email of a kind a minute.

Sessions act as their user with full access. API tokens can't manage tokens or sessions, and get only what their policies grant.

The cookie, sign-in and sign-out routes (`POST /accounts`, `POST /sessions/password`, `POST /sessions/email-code/verify`, `DELETE /sessions/current`) are marked `@Onkt.http` in the contract: onekit's server ignores response headers, so they're mounted by hand with the generated types. The TypeScript client still gets typed methods for them.

## Configuration

Every setting is read from `IDENTITY_<SETTING>`, then `<SETTING>`.

| Variable | Default | |
| --- | --- | --- |
| `IDENTITY_DATABASE_URL` | required | Postgres |
| `IDENTITY_PORT` | `7100` | Listen port |
| `IDENTITY_PUBLIC_URL` | `http://localhost:5173` locally, else required | The accounts web app; emailed links point here |
| `IDENTITY_RESEND_API_KEY` | required outside local | Sends email through Resend. Unset locally, email is logged instead |
| `IDENTITY_MAIL_FROM` | `Overbuilt <accounts@overbuilt.sh>` | Sender |
| `IDENTITY_COOKIE_DOMAIN` | unset (host-only) | `.overbuilt.sh` to share the session across apps |
| `APP_ENV` | production | `local` for development |

## Develop

```bash
make dev SERVICE=identity   # Postgres, contracts, migrations, then the server on :7100
make test SERVICE=identity
```

Without a Resend key, emails are printed to the log, so sign-in codes and links are in the server output. To send real email locally, put `IDENTITY_RESEND_API_KEY=re_...` in the repository's gitignored `.env`. Only `make dev` and `make run` load it, so tests never send email.
