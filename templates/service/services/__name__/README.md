# __name__

What this service does, in a sentence or two.

The API is defined in [`contracts/__name__/v1`](../../contracts/__name__/v1) and served under `/__name__/v1`.

## Contexts

- `example`: the template's example. Replace it with the service's real contexts.

Each context lives in `src/contexts/<context>/` with `domain`, `application`, `infrastructure` and `interface` layers; see the repository's `AGENTS.md`.

## Configuration

Every setting is read from `__NAME___<SETTING>`, then `<SETTING>`.

| Variable | Default | |
| --- | --- | --- |
| `__NAME___DATABASE_URL` | required | Postgres |
| `__NAME___PORT` | `__port__` | Listen port |
| `APP_ENV` | production | `local` for development |

## Develop

```bash
make dev SERVICE=__name__      # Postgres, contracts, migrations, then the server on :__port__
make test SERVICE=__name__
```
