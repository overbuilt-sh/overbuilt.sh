# tasks

What this service does, in a sentence or two.

The API is defined in [`contracts/tasks/v1`](../../contracts/tasks/v1) and served under `/tasks/v1`.

## Contexts

- `example`: the template's example. Replace it with the service's real contexts.

Each context lives in `src/contexts/<context>/` with `domain`, `application`, `infrastructure` and `interface` layers; see the repository's `AGENTS.md`.

## Configuration

Every setting is read from `TASKS_<SETTING>`, then `<SETTING>`.

| Variable | Default | |
| --- | --- | --- |
| `TASKS_DATABASE_URL` | required | Postgres |
| `TASKS_PORT` | `7101` | Listen port |
| `APP_ENV` | production | `local` for development |

## Develop

```bash
make dev SERVICE=tasks      # Postgres, contracts, migrations, then the server on :7101
make test SERVICE=tasks
```
