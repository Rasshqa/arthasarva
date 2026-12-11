# ArthaSarva Operational & Rollback Runbook

Target Freeze: **January 6, 2027, 23:59 WIB** (zero code changes after freeze)  
Mandatory Live Demo Window: **January 6 to January 19, 2027** (kept online through **January 30, 2027** Awarding)  
Final Live Demo Recovery Budget: **2 minutes maximum**

---

## 1. Always-On Architecture Overview

All backend services run on a single always-on VPS using Docker Compose with zero cold-start scale-to-zero behavior and zero external S3/R2/Redis dependencies:

- `caddy`: Reverse proxy + automatic HTTPS TLS (`Caddyfile`), 15 MB upload cap.
- `app`: Compiled Rust binary (`./arthasarva`), HTTP server on internal port `8000`, healthcheck at `GET /up`, structured JSON logs.
- `worker`: Same compiled binary running `./arthasarva queue:work --concurrency=4 --sleep=1 --max-time=3600`, auto-restarted by Docker.
- `scheduler`: Same compiled binary running `./arthasarva schedule:run` every 60 seconds for hourly cleanup of expired (`> 24h`) demo workspaces and `/data/uploads` files.
- `postgres`: `postgres:16-alpine` on internal Docker network only (not exposed to the public internet).
- `migrate`: One-shot init container running `./arthasarva migrate --force` before `app`, `worker`, and `scheduler` start.

---

## 2. Standard Deploy & Tagging (Before Freeze)

Always tag every release image so rollback requires zero Rust recompilation:

```bash
export APP_IMAGE_TAG="release-$(date +%Y%m%d-%H%M)"
docker compose build
docker compose up -d
docker compose ps
curl -fsS http://127.0.0.1:${HTTP_PORT:-80}/up
```

Verify structured JSON logs and healthy containers:

```bash
docker compose logs --tail=50 app worker
```

---

## 3. Instant Image Rollback (< 30 Seconds)

If a newly deployed image degrades stability before the January 6 freeze, revert immediately to the last known good image tag:

```bash
export APP_IMAGE_TAG="<last-good-tag>"
docker compose up -d --no-build app worker scheduler
docker compose ps
curl -fsS http://127.0.0.1:${HTTP_PORT:-80}/up
```

Note: Database migrations are strictly forward-only. Never drop tables during an incident; deploy a corrective migration only after service is restored.

---

## 4. Two-Minute Final Live Demo Recovery Playbook (January 17, 2027)

| Incident | Signal | Immediate Action | Target Recovery |
| :--- | :--- | :--- | :--- |
| **Queue worker stalled or exited** | Agent run stays `QUEUED` > 10s or `worker` unhealthy in `docker compose ps` | `docker compose restart worker` | < 15s |
| **Gemini Vision API `429` or timeout (`> 15s`)** | Structured JSON log shows timeout/rate-limit error on `extract_receipt_ocr` | Switch `GEMINI_API_KEY` to reserved Final-day key (or swap `GEMINI_FALLBACK_MODEL`) in `.env` and run `docker compose up -d --no-build app worker`. Golden demo receipts automatically serve from SHA-256 cache. | < 20s |
| **Demo workspace state is messy** | Unexpected rows visible during demo | Click **Reset Demo** in UI (`POST /api/v1/demo/reset`) to restore only the presenter's `X-Workspace-ID` session. | < 3s |
| **HTTP app unresponsive** | External `/up` uptime alert or `502` from Caddy | `docker compose restart app` and inspect `docker compose logs --tail=80 app`. | < 20s |
| **Venue Wi-Fi or host blackout** | Unreachable for > 60s | Switch immediately to the local backup recording of the frozen January 6 commit. | < 15s |

---

## 5. Day-6 Stability Gate Fallback (December 16, 2026)

If `laravel-rust` (`0.x` beta) exhibits blocking issues on durable workflows or PostgreSQL migrations by **December 16, 2026**:

1. Switch the application layer to standard **Laravel PHP** (`PHP-FPM + Nginx`) inside the same single container deployment.
2. Compile `src/domain/accounting/` as a standalone static Rust CLI binary (`artha-engine`, built with `--release`) copied into `/usr/local/bin/artha-engine` inside the same container and invoked directly via `Process::run()`.
3. Keep the exact same PostgreSQL schema, `X-Workspace-ID` isolation contract, `agent_run_steps` 1 to 1.5s short polling, and `/data/uploads` persistent local volume. Zero additional HTTP microservices.

---

## 6. External Uptime Monitoring & Disk Hygiene (Jan 6 to Jan 30, 2027)

- Configure an external 5-minute uptime probe (e.g., UptimeRobot / BetterStack) against `https://<APP_DOMAIN>/up` with alert routing to the team chat.
- Docker JSON log rotation is capped at `10m` x `5` files per container (`max 50 MB` per service) so verbose traffic during QR voting cannot exhaust VPS disk space.
- Check VPS disk and PostgreSQL table health daily during QR voting (Jan 11 to Jan 19):

```bash
df -h / /var/lib/docker
docker compose exec postgres psql -U "${POSTGRES_USER:-arthasarva}" -d "${POSTGRES_DB:-arthasarva}" -c "SELECT count(*) AS demo_workspaces FROM workspaces WHERE is_demo = true;"
```
