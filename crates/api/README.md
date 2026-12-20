# api

Every service in one process, on one port: how `api.overbuilt.sh` runs. Each service keeps its own routes (`/identity/v1`, `/tasks/v1`), settings, database and migrations. They still call each other over HTTP, here to this same process (`PLATFORM_URL`, set automatically). Any service can move out to a process of its own without code changes.

```bash
api migrate      # every service's migrations; run before serving a new version
api serve        # the default
api healthcheck  # for container health checks
```

`GET /healthz` reports the process is up, and `GET /readyz` checks every service's database.

## Production settings

Settings are read as `<NAME>_<SETTING>`, then `<SETTING>`. The api's own use the `API_` prefix, and each service's use its own name.

| Variable | Example | |
| --- | --- | --- |
| `APP_ENV` | `production` | Anything but `local`/`dev` is production (the image sets it) |
| `API_PORT` | `7080` | Listen port |
| `API_URL` | `https://api.overbuilt.sh` | Where clients reach the API: the OAuth issuer, and MCP metadata |
| `CORS_ORIGINS` | `https://*.overbuilt.sh` | Origins allowed to call with credentials |
| `IDENTITY_DATABASE_URL` | `postgres://identity:…@db/identity` | One database and role per service |
| `TASKS_DATABASE_URL` | `postgres://tasks:…@db/tasks` | |
| `DATABASE_MAX_CONNECTIONS` | `10` | Per service; the default is 10 |
| `IDENTITY_PUBLIC_URL` | `https://accounts.overbuilt.sh` | The accounts app: emailed links and the OAuth consent page |
| `IDENTITY_COOKIE_DOMAIN` | `.overbuilt.sh` | Shares the session cookie with every app |
| `TASKS_APP_URL` | `https://tasks.overbuilt.sh` | The tasks app, for links in emails |
| `RESEND_API_KEY` | `re_…` | Email, for every service |
| `LOG_FORMAT` | `json` | The default in production |

Locally, `make api` runs it on `:7080` with each service's local database. Port 7000 is avoided because macOS AirPlay Receiver listens there.
