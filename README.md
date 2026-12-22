# API Monitor

Register APIs, then track uptime, response times, failures and history.
Rust · Axum · PostgreSQL · React · Docker.

## Layout

```
crates/core     shared: DB pool + migrations, models, plan limits, URL/SSRF validation
crates/api      Axum server: auth, monitor CRUD
crates/worker   checker (stub for now: logs how many monitors are due)
migrations/     SQL, embedded into the binaries and applied on boot
```

## Run it

With Docker (db + api + worker):

```bash
docker compose up --build
```

Or run the binaries locally against the compose database:

```bash
cp .env.example .env
docker compose up -d db
cargo run -p apimon-api        # terminal 1
cargo run -p apimon-worker     # terminal 2
cargo test --workspace
```

## API

| Method | Path | Notes |
|---|---|---|
| GET | `/health` | checks the DB connection |
| POST | `/api/auth/register` | `{email, password}` → `{token, user}` |
| POST | `/api/auth/login` | `{email, password}` → `{token, user}` |
| GET | `/api/me` | Bearer token |
| GET / POST | `/api/monitors` | list / create |
| GET / PATCH / DELETE | `/api/monitors/{id}` | |

```bash
B=http://localhost:8080
TOKEN=$(curl -s -X POST $B/api/auth/register -H 'content-type: application/json' \
  -d '{"email":"me@example.com","password":"supersecret1"}' | sed 's/.*"token":"\([^"]*\)".*/\1/')

curl -s -X POST $B/api/monitors -H "authorization: Bearer $TOKEN" -H 'content-type: application/json' \
  -d '{"name":"My API","url":"https://api.example.com/health","interval_s":300}'
```

Monitor fields: `name`, `url`, `method` (GET/HEAD/POST), `expected_status` (default 200),
`timeout_ms` (default 10000), `interval_s` (default 300), `enabled` (PATCH only).
Errors look like `{"error": {"code": "...", "message": "..."}}`.

## Plans (enforced in the API)

| | Free | Pro | Team |
|---|---|---|---|
| Monitors | 5 | 50 | 250 |
| Min interval | 300 s | 60 s | 30 s |
| History | 7 days | 90 days | 365 days |

Limits live in `crates/core/src/plan.rs`. Until Stripe is wired up (step 6),
upgrade a user by hand: `UPDATE users SET plan = 'pro' WHERE email = '...';`

## Security notes

- Monitor URLs are validated at registration (http/https only, no credentials,
  no localhost/private/link-local/metadata IPs). **This is not enough on its own:**
  a hostname can resolve to a private IP, so the worker must re-check every
  resolved address with `is_blocked_ip` before connecting, and again after each redirect.
- Passwords use Argon2; tokens are HS256 JWTs. Set a strong `JWT_SECRET` (32+ chars).
- Not done yet: login/register rate limiting, email verification, password reset, token revocation.

## Build order

1. ✅ Auth, monitor CRUD, migrations, Docker, workspace
2. Worker: claim due monitors (`FOR UPDATE SKIP LOCKED`), run checks, write `checks`
3. React dashboard: monitor list, latency chart, uptime %
4. Incidents + email alerts (open after 2-3 consecutive failures, resolve on first success)
5. Hourly rollups, monthly partitions, per-plan retention
6. Stripe checkout + webhook → `users.plan`
7. Public status pages, multi-region workers
