# Randevum

Clinic management: patients, doctors, appointments and staff accounts.

- **backend/** — Rust HTTP API on [warp](https://github.com/seanmonstar/warp), PostgreSQL via sqlx.
- **frontend/** — Rust/WebAssembly single-page app on [Yew](https://yew.rs), built with [Trunk](https://trunkrs.dev).
- **shared/** — request/response types used by both sides, so the JSON shape cannot drift.

## Features

- Sign-in with Argon2id-hashed passwords. Sessions live in an `HttpOnly`, `SameSite=Strict`
  cookie that page scripts cannot read; only a hash of each token is stored server-side.
- Repeated failed logins are throttled (5 per account and 20 per client IP per 15 minutes; `429`
  with `Retry-After`), and state-changing requests must carry `X-Requested-With` as CSRF defence.
- Two roles: **admin** (manages users and doctors, can delete patients) and **staff** (everything else).
- Patients: register, edit, search by name / national ID / phone, view appointment history.
- Doctors: add, edit, deactivate (inactive doctors keep their history but take no new bookings).
- Appointments: day view with doctor filter, book / edit / cancel / complete / no-show.
  Double-booking a doctor is blocked by a PostgreSQL exclusion constraint, so concurrent
  bookings cannot race past it. Cancelled and no-show slots can be rebooked.
- Today dashboard with counts and the day's schedule.

## Running in development

Enter the dev shell (`nix develop`; see the note on the flake below), which provides Rust (with the wasm target), Postgres,
sqlx-cli and Trunk, and sets `DATABASE_URL`.

```sh
# 1. Database (Postgres on :5433, data in ./data)
backend-services up          # or `backend-services up -D` to run it in the background

# 2. API on http://127.0.0.1:3000 (runs migrations on start)
RANDEVUM_ADMIN_PASSWORD=change-me-now cargo run

# 3. Frontend with live reload on http://127.0.0.1:8080 (proxies /api to :3000)
cd frontend && trunk serve
```

On first start, if there are no users, the server creates the account `admin` with the password
from `RANDEVUM_ADMIN_PASSWORD`, or generates one and prints it in the log.

## Production-style run

```sh
(cd frontend && trunk build --release)   # writes frontend/dist
cargo build --release
DATABASE_URL=postgres://… ./target/release/randevum
```

The server serves `frontend/dist` itself, with client-side routes falling back to `index.html`.

### Configuration

| Variable                  | Default          | Notes                                                    |
| ------------------------- | ---------------- | -------------------------------------------------------- |
| `DATABASE_URL`            | —                | Required.                                                |
| `BIND_ADDR`               | `127.0.0.1:3000` |                                                          |
| `FRONTEND_DIST`           | `frontend/dist`  | API-only if it has no `index.html`.                      |
| `SESSION_TTL_HOURS`       | `12`             |                                                          |
| `RANDEVUM_ADMIN_PASSWORD` | random           | Only used when the users table is empty.                 |
| `COOKIE_SECURE`           | `true`           | Marks the session cookie `Secure`. Browsers accept that on `localhost`; turn off only for plain-HTTP deployments on other hosts. |
| `BEHIND_PROXY`            | `false`          | Take the client IP for login throttling from the last `X-Forwarded-For` entry. Enable only behind a reverse proxy that sets it. |
| `RUST_LOG`                | `randevum=info,warp=info` |                                                 |
| `TZ`                      | system           | Determines "today" on the server; see below.             |

The migration needs `CREATE EXTENSION btree_gist` (superuser, or pre-created by a DBA).

### Time zone

Appointment times are stored as clinic-local wall-clock times (`TIMESTAMP`). Run the server
in the clinic's time zone so the dashboard's "today" matches the front desk's.

## API

All endpoints are under `/api` and take and return JSON. Login sets the `randevum_session` cookie,
which every other endpoint requires. Requests other than GET/HEAD must send an
`X-Requested-With` header (any value). Errors are `{"error": "message"}` with a matching status code.

| Method | Path                            | Who   |
| ------ | ------------------------------- | ----- |
| POST   | `/auth/login`                   | anyone |
| POST   | `/auth/logout`                  | user  |
| GET    | `/auth/me`                      | user  |
| POST   | `/auth/password`                | user  |
| GET    | `/dashboard`                    | user  |
| GET    | `/patients?q=`                  | user  |
| POST   | `/patients`                     | user  |
| GET/PUT | `/patients/{id}`               | user  |
| DELETE | `/patients/{id}`                | admin |
| GET    | `/doctors`                      | user  |
| POST   | `/doctors`                      | admin |
| PUT/DELETE | `/doctors/{id}`             | admin |
| GET    | `/appointments?date=&doctor_id=&patient_id=` | user |
| POST   | `/appointments`                 | user  |
| GET/PUT/DELETE | `/appointments/{id}`    | user  |
| PUT    | `/appointments/{id}/status`     | user  |
| GET/POST | `/users`                      | admin |
| DELETE | `/users/{id}`                   | admin |

## Checks

```sh
# Unit tests plus integration tests that run the real routes against PostgreSQL.
# Needs the database running; each test gets its own throwaway database.
cargo test --workspace --exclude randevum-frontend

cargo clippy -p randevum-frontend --target wasm32-unknown-unknown

# Browser smoke test against a running server (re-runnable on the same database)
E2E_PASSWORD=… nix develop .#e2e -c python e2e/smoke.py
```

## Note on the flake

Nix only sees files that git tracks. Until the project files are added to git, the flake has
to be loaded as `path:.` (for example `nix develop path:.`), and that copies the *whole* folder,
including `target/` and `data/`, into the Nix store on every evaluation. After `git add`, plain
`nix develop` works and copies only tracked files.
