# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

EduSaaS is a multi-tenant education management SaaS platform for outdoor/camp education businesses. It supports two user-facing surfaces:
- **B-end (管理端)**: Web admin (`web_admin`) + WeChat miniprogram (`miniprogram`) for HQ staff, base managers, teachers, and finance
- **C-end (客户端)**: WeChat miniprogram pages for parents/customers to view schedules, honors, orders

The platform has a strict **HQ (总部) → Base (基地)** tenant hierarchy. Every resource is scoped to an `hq_id`, and most base-level resources are also scoped to a `base_id`. JWTs carry both IDs plus a `roles` array.

---

## Architecture

### Services (docker-compose)

| Service | Tech | Port | Container name |
|---|---|---|---|
| `core_api` | Rust / Axum + SQLx | 8000 | `edusaas_core_api` |
| `ai_api` | Python / FastAPI | 8001 | `edusaas_ai_api` |
| `web_admin` | Next.js 14 (App Router) | 3000 | `edusaas_web_admin` |
| `db` | PostgreSQL 15 | 5432 | `edusaas_db` |

Static uploads are served from `/uploads` via `ServeDir` in the Rust API.

### core_api (Rust)

- **Entry**: `core_api/src/main.rs` — registers all routes, applies `auth_middleware` to protected routes via `route_layer`
- **Auth**: `src/middleware.rs` — validates JWT Bearer tokens and injects `Claims` into request extensions. Dev bypass: any token starting with `dev_token_` skips JWT validation
- **Handlers**: `src/handlers/` — one file per domain (e.g., `finance.rs`, `class.rs`, `customer_auth.rs`). Handlers extract `Claims` via `FromRequestParts` to get the current user's `hq_id`/`base_id`/`roles`
- **Models**: `src/models.rs` — all Serde/SQLx structs in one file
- **DB migrations**: `core_api/migrations/` — run automatically at startup via `sqlx::migrate!()`
- **AppState**: holds `PgPool`, `jwt_secret`, `ai_api_url`, `reqwest::Client`

API prefix: `/api/v1/`  
Public routes (no auth): `/health/db`, `/health/ai`, `/api/v1/auth/login`, `/api/v1/auth/register`, `/api/v1/auth/wechat-login`, `/api/v1/verify/:code`

### web_admin (Next.js)

- **Auth**: NextAuth v4 with Credentials provider. Login calls `core_api/auth/login`, decodes the JWT, and stores `rawToken` + all claims in the session. See `src/lib/authOptions.ts`
- **Route groups**: `(public)` for login page, `(app)` for authenticated pages
- **Route protection**: `src/middleware.ts` uses `withAuth` + role-based redirects. `role.hq.*` → `/hq/*`, `role.base.*` → `/base/*`
- **API calls (server-side)**: `src/lib/api.ts` — server-only helper that reads the session token and calls `core_api` using the internal Docker hostname `edusaas_core_api:8000`
- **API calls (client-side)**: fetch directly to `NEXT_PUBLIC_API_URL` (set to the LAN IP in `.env.local`), attaching the `rawToken` from the session
- **UI**: Tailwind CSS v4 + custom SoftUI theme (`src/lib/softui-theme.ts`, `src/components/ui/SoftUI.tsx`). Uses Recharts for charts, FullCalendar for schedule views
- **Dashboard**: Role-specific dashboard components in `src/components/dashboard/hq-roles/` and `src/components/dashboard/base-roles/`

### miniprogram (WeChat)

- **Subpackages** (lazy-loaded): `pkg_hq`, `pkg_base`, `pkg_customer`, `pkg_finance`, `pkg_teacher`
- **State management**: MobX (`mobx-miniprogram`) — `store/userStore.js` holds `token`, `userInfo`, `role` (values: `HQ`, `BASE`, `CONSUMER`, `GUEST`)
- **HTTP**: `services/request.js` wraps `wx.request`, auto-attaches Bearer token from `userStore`
- **API base URL**: `config/index.js` — `http://localhost:8000` for simulator, use LAN IP for real device testing
- **Dev auto-login**: `app.js` has `DEV_MODE_AUTO_LOGIN = true` flag. Toggle `DEV_USER_TYPE` between `'B_END'` and `'C_END'` for testing different flows

### Database

- Schema init: `db/init.sql` (bootstrapped into Docker on first run)
- Seed data: `db/seed_workspace.sql`
- Additional migrations: `db/migrations/` (applied manually or via init scripts, separate from the Rust runtime migrations in `core_api/migrations/`)
- All monetary values stored in **cents** (integer), converted to float in API payloads

---

## Commands

### Start everything (Docker)
```bash
docker-compose up --build
```

### core_api (Rust)
```bash
cd core_api
cargo build
cargo run
cargo check          # fast type-check without linking
cargo clippy         # linter
```
Env vars required: `DATABASE_URL`, `JWT_SECRET`. Optional: `AI_API_URL`, `CORS_ALLOWED_ORIGINS`.

### web_admin (Next.js)
```bash
cd web_admin
npm install
npm run dev          # starts on 0.0.0.0:3000
npm run build
npm run lint
```
Required env vars (`.env.local`): `NEXT_PUBLIC_API_URL`, `CORE_API_URL`, `NEXTAUTH_URL`, `NEXTAUTH_SECRET`.

### miniprogram
Open `miniprogram/` directory in WeChat DevTools. No build step — runs directly in the IDE.

---

## Role System

Roles follow the pattern `role.{scope}.{function}`:
- `role.hq.admin`, `role.hq.finance`, `role.hq.operation`, `role.hq.hr` — HQ staff
- `role.base.principal`, `role.base.teacher`, `role.base.finance`, `role.base.academic` — Base staff
- `CONSUMER` — C-end customer (parent/guardian)

The JWT `Claims` struct (`models.rs:26`) carries the full role list plus `hq_id` and optional `base_id`.

---

## Key Conventions

- **Money**: always stored and transmitted in cents (`i32` / `i64`). Divide by 100 for display.
- **Tenant isolation**: every DB query must filter by `hq_id` (extracted from JWT Claims). Base-scoped queries also filter by `base_id`.
- **C-end vs B-end auth**: C-end customers authenticate via WeChat OAuth (`wechat-login` endpoint); B-end staff use email/password. The `Claims.roles` field distinguishes them — C-end users have `["CONSUMER"]`.
- **`name_key` fields**: many entities use `name_key` (e.g., courses, materials) instead of a plain name — these are i18n keys or human-readable identifiers shared across HQ.
- **File uploads**: `POST /api/v1/upload` → stores files under `uploads/` → served at `/uploads/{filename}`. Frontend stores the returned URL path.
