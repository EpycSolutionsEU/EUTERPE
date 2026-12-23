# EUTERPE Backend Deployment

> **Status:** Binding (project-specific)
> **Scope:** the EUTERPE backend (`euterpe-server`)
> **Source:** EpycSolutions Group Development Standard,
> [DevOps and Infrastructure](devops-and-infrastructure.md)

This document describes how to run the EUTERPE backend locally and how to host it
on a server behind nginx. The backend is the mandatory, centrally operated
component for EUTERPE account features (registration, authentication, e-mail
verification, login/logout, password reset, profiles, sessions, devices, cloud
sync, subscriptions and entitlements); see
[ADR 0001](../architecture/adr/0001-mandatory-central-backend.md).

Releases and updates do **not** belong to the backend. They stay on GitHub (see
[EUTERPE Releases](euterpe-releases.md)). Nothing in this document changes that.

## 1. Layout

| Path | Purpose |
| --- | --- |
| [`deploy/backend/Dockerfile`](../../deploy/backend/Dockerfile) | Multi-stage image building only `euterpe-server`. |
| [`deploy/backend/docker-compose.yml`](../../deploy/backend/docker-compose.yml) | Single service, published on the loopback interface. |
| [`deploy/backend/.env.example`](../../deploy/backend/.env.example) | Configuration template (copy to `.env`). |
| [`deploy/backend/nginx/euterpe-backend.conf`](../../deploy/backend/nginx/euterpe-backend.conf) | TLS reverse proxy example. |

## 2. Configuration

The backend is configured entirely through the environment. `EUTERPE_BIND` and
`EUTERPE_DB` have defaults; the rest are optional and selected explicitly.

| Variable | Default | Purpose |
| --- | --- | --- |
| `EUTERPE_BIND` | `127.0.0.1:8787` | Listen address of the HTTP server. |
| `EUTERPE_DB` | `euterpe-server.sqlite` | SQLite database file (created if missing). |
| `EUTERPE_DEV_MODE` | off | When `1`/`true`/`yes`, one-time e-mail tokens are returned by the API. **Must be off in production.** |
| `RUST_LOG` | `info` | Log filter (`tracing`). |
| `EUTERPE_PAYMENT_PROVIDER` | unset | Set to `stripe` to enable billing. |
| `EUTERPE_STRIPE_SECRET_KEY` | unset | Stripe API secret. |
| `EUTERPE_STRIPE_WEBHOOK_SECRET` | unset | Stripe webhook signing secret. |
| `EUTERPE_STRIPE_PRICE_<PLAN>` | unset | Maps a plan id to a Stripe price, e.g. `EUTERPE_STRIPE_PRICE_PREMIUM`. |

Plan ids are `free` and `premium`. When no payment provider is configured, every
commercial action answers `503 not_configured` instead of inventing a payment.

The backend does **not** read `EUTERPE_BACKEND_URL`: that variable is the
compile-time backend URL of the *desktop client* (`euterpe-core`). Building or
running the backend never requires it.

## 3. Run locally without Docker

From the repository root:

```bash
EUTERPE_DEV_MODE=1 RUST_LOG=debug cargo run -p euterpe-server
```

This creates `euterpe-server.sqlite` in the working directory and listens on
`127.0.0.1:8787`. Because the backend does not depend on `euterpe-core`, the
build needs no `EUTERPE_BACKEND_URL`.

## 4. Run locally with Docker

```bash
cd deploy/backend
cp .env.example .env          # once; .env is ignored by git
docker compose up -d --build
docker compose logs -f
```

The service is published on `127.0.0.1:8787` (change `EUTERPE_HOST_PORT` in
`.env`), the database lives in the `euterpe-backend_euterpe-data` volume, and the
container health check polls `/health`.

## 5. Verify and smoke-test

```bash
# 1. Liveness and capability report
curl -fsS http://127.0.0.1:8787/health
curl -fsS http://127.0.0.1:8787/server/info

# 2. Register (development mode returns the verification token)
curl -sS -X POST http://127.0.0.1:8787/auth/register \
  -H 'content-type: application/json' \
  -d '{"email":"you@example.com","password":"correct-horse","displayName":"You",
       "deviceId":"dev-1","deviceName":"Laptop","platform":"macos"}'

# 3. Confirm the e-mail with the returned emailTicket.token
curl -sS -X POST http://127.0.0.1:8787/auth/verify-email \
  -H 'content-type: application/json' -d '{"token":"<ticket token>"}'

# 4. Use the returned session token
curl -sS http://127.0.0.1:8787/auth/me -H "Authorization: Bearer <token>"
```

Response shapes are JSON with `camelCase` keys. Errors are JSON with a stable
`code` and a `message`.

### HTTP API

| Method | Path | Auth |
| --- | --- | --- |
| `GET` | `/health` | no |
| `GET` | `/server/info` | no |
| `POST` | `/auth/register`, `/auth/login` | no |
| `POST` | `/auth/verify-email` | no (token in body) |
| `POST` | `/auth/logout`, `/auth/verify-email/request` | bearer |
| `POST` | `/auth/password-reset/request`, `/auth/password-reset/confirm` | no |
| `GET` | `/auth/me` | bearer |
| `PATCH` | `/account/profile` | bearer |
| `POST` | `/account/password` | bearer |
| `GET` | `/account/sessions` | bearer |
| `POST` | `/account/sessions/revoke-others` | bearer |
| `DELETE` | `/account/sessions/{id}` | bearer |
| `GET` | `/account/devices` | bearer |
| `DELETE` | `/account/devices/{id}` | bearer |
| `GET` | `/sync/pull`, `POST` `/sync/push` | bearer |
| `GET` | `/billing/plans`, `/billing/status` | no |
| `GET` | `/billing/entitlements`, `/billing/subscription`, `/billing/invoices` | bearer |
| `POST` | `/billing/checkout`, `/billing/cancel` | bearer |
| `POST` | `/billing/webhook` | provider signature |

## 6. Host on a server

Prerequisites: a Linux host (the steps below use Ubuntu 22.04/24.04), a DNS
`A`/`AAAA` record pointing the backend hostname at the server, and root or sudo.

### 6.1 Install the tooling

```bash
sudo apt-get update
sudo apt-get install -y docker.io docker-compose-v2 nginx certbot python3-certbot-nginx git
sudo usermod -aG docker "$USER"   # re-login for it to take effect
```

### 6.2 Fetch the backend

```bash
sudo mkdir -p /opt/euterpe && sudo chown "$USER" /opt/euterpe
git clone --branch dev https://github.com/EpycSolutionsEU/EUTERPE.git /opt/euterpe
cd /opt/euterpe/deploy/backend
```

Pin production to a specific revision (a tag or commit) rather than a moving
branch, so every deployment is traceable and rollback-able.

### 6.3 Configure and start

```bash
cp .env.example .env
chmod 600 .env
# Edit .env: set EUTERPE_DEV_MODE=0 and, if billing is live, the Stripe values.
docker compose up -d --build
docker compose ps
```

### 6.4 TLS reverse proxy

```bash
sudo cp nginx/euterpe-backend.conf /etc/nginx/sites-available/euterpe-backend
sudo sed -i 's/audio-backend.example.com/YOUR.DOMAIN.TLD/g' \
  /etc/nginx/sites-available/euterpe-backend
sudo ln -s /etc/nginx/sites-available/euterpe-backend /etc/nginx/sites-enabled/euterpe-backend
sudo nginx -t
sudo certbot --nginx -d YOUR.DOMAIN.TLD
sudo systemctl reload nginx
```

The proxy terminates TLS and forwards to `127.0.0.1:8787`, so the backend itself
is never exposed directly.

### 6.5 Firewall

Only `80` and `443` must be reachable. The backend port stays on the loopback
interface.

```bash
sudo ufw allow OpenSSH
sudo ufw allow 'Nginx Full'
sudo ufw enable
```

### 6.6 Verify

```bash
curl -fsS https://YOUR.DOMAIN.TLD/health
curl -fsS https://YOUR.DOMAIN.TLD/server/info
```

## 7. Operations

### 7.1 Backups

The database is a single SQLite file (WAL mode) in the `euterpe-data` volume.
Back up the volume while the service is running with a consistent snapshot:

```bash
docker compose exec euterpe-server \
  sh -c 'sqlite3 "$EUTERPE_DB" ".backup /data/backup.sqlite"' 2>/dev/null \
  || docker run --rm \
       -v euterpe-backend_euterpe-data:/data \
       -v "$PWD":/backup alpine \
       sh -c 'tar czf /backup/euterpe-$(date +%F).tgz -C /data .'
```

Define and document the backup frequency and retention (see the
[DevOps standard](devops-and-infrastructure.md), section 14).

### 7.2 Upgrade and rollback

```bash
git fetch --tags
git checkout <tag-or-commit>
cd deploy/backend && docker compose up -d --build
```

Rollback is the same procedure with the previous revision. Because the schema is
created with `CREATE TABLE IF NOT EXISTS`, a downgrade that removes columns would
need a manual migration — treat schema changes as requiring a migration and
rollback plan.

### 7.3 Monitoring

- `/health` returns `ok`; `/server/info` reports version, `devMode`, the mail
  transport status and the payment-provider status.
- Logs go to stdout (`docker compose logs -f`) and contain no secrets.
- The container health check surfaces readiness in `docker compose ps`.

## 8. Security notes

- Serve HTTPS only. Keep the backend on the loopback interface behind nginx.
- Keep `EUTERPE_DEV_MODE` off in production; it exposes one-time tokens.
- Store secrets only in `.env` (mode `600`) or a secret manager, never in the
  image or the repository.
- The desktop client talks to the backend over `reqwest`, so no browser CORS
  configuration is required.

## 9. Point the EUTERPE client at the backend

The client resolves its backend URL at build time from `EUTERPE_BACKEND_URL`
(the backend does not use it):

```bash
export EUTERPE_BACKEND_URL=https://YOUR.DOMAIN.TLD
```

For CI and releases, set the GitHub repository variable `EUTERPE_BACKEND_URL`
(Settings → Secrets and variables → Actions → Variables) to the same value. A
release build fails if it is missing.

## 10. Known limitations

- **Single node.** State lives in one SQLite file; run one instance. Do not scale
  horizontally without moving to a shared database.
- **E-mail transport.** The backend ships only the console mailer: verification
  and reset messages are written to the log and the API reports
  `delivered = false`. There is no SMTP transport yet, so in production an
  operator completes verification from the logs. `EUTERPE_DEV_MODE` is the
  supported way to test the full flow, and must not be used in production.
- **No application-level rate limiting.** Brute-force protection for login and
  reset endpoints is not built in; consider limiting at the proxy for public
  deployments.
- **Billing is optional.** Without a payment provider the commercial endpoints
  report `not_configured`; no subscription or invoice is ever fabricated.
- **Releases stay on GitHub.** The backend hosts no release or update data.
