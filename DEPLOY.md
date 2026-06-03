# EduSaaS 生产部署指南

本指南覆盖后端安全关键路径（数据库 + core_api + ai_api）的生产部署。前端（web_admin / 小程序）部署见文末。

---

## 0. 与开发环境的关键差异（务必理解）

| 维度 | 开发 (`docker-compose.yml`) | 生产 (`docker-compose.prod.yml`) |
|---|---|---|
| dev_token_ 后门 | `ALLOW_DEV_TOKEN=true` 开启 | **不设置 → 后门彻底关闭** |
| 密钥 | 硬编码在 compose 里 | 经 `.env` 注入，缺失即启动失败 |
| core_api | `cargo-watch` 挂载源码、运行期编译 | `Dockerfile.prod` 产出的 release 二进制 |
| 编译期查询校验 | 连库 / 离线缓存 | `SQLX_OFFLINE=true` 用提交的 `.sqlx` 缓存，构建不连库 |
| 建表 | 运行期 `sqlx::migrate!` 自动应用（迁移已编译进二进制） | 同左 |
| 数据库端口 | 映射到宿主 5432 | 默认不对外暴露 |

> **后门为什么这样设计？** `dev_token_` 前缀的请求只有在显式 `ALLOW_DEV_TOKEN=true` 时才被接受；生产 compose 刻意不提供该变量，因此任何 `Authorization: Bearer dev_token_*` 一律 401。详见 `core_api/src/middleware.rs`。

---

## 1. 准备密钥

```bash
cp .env.example .env
```

编辑 `.env`，至少填好以下强随机值：

```bash
# 生成示例
openssl rand -base64 24   # 用作 POSTGRES_PASSWORD
openssl rand -base64 48   # 用作 JWT_SECRET
```

- `JWT_SECRET`：一旦泄露，任何人可伪造任意租户/角色 token，**务必随机且保密**。
- `CORS_ALLOWED_ORIGINS`：填正式前端域名（逗号分隔），例如 `https://admin.yourdomain.com`。
- 微信支付 `WECHAT_*` 可留空（留空时 `/api/v1/finance/prepay` 返回 503，不影响其余功能）。

`.env` 已在 `.gitignore` 忽略，切勿提交。

---

## 2. 构建与启动

```bash
docker compose -f docker-compose.prod.yml up -d --build
```

首次启动流程：
1. `db` 起来并用 `db/init.sql` 初始化基础表（41 张）。
2. `core_api` 用 `.sqlx` 离线缓存编译出 release 二进制（构建期不连库）。
3. `core_api` 启动后由 `sqlx::migrate!` 自动应用 `core_api/migrations/0001–0007`，补齐完整 schema（约 57 个关系）。

查看状态 / 日志：

```bash
docker compose -f docker-compose.prod.yml ps
docker compose -f docker-compose.prod.yml logs -f core_api
```

健康检查：

```bash
curl -fsS http://<host>:8000/health/db   # 数据库连通即 200
```

---

## 3. 初始管理员

`db/init.sql` 会播种一个总部管理员：

- 邮箱：`admin@edusaas.com`
- 初始密码：`password123`（通过 pgcrypto 现场生成 bcrypt 哈希）

> **上线后第一件事：立即登录并修改该密码。** 生产环境建议改邮箱或重建管理员。

登录自测：

```bash
curl -s -X POST http://<host>:8000/api/v1/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"email":"admin@edusaas.com","password":"password123"}'
# 返回 {"token":"..."} 即正常
```

---

## 4. 上线前安全自检清单

- [ ] `.env` 中 `JWT_SECRET` / `POSTGRES_PASSWORD` 已改为强随机值，未沿用样例。
- [ ] 生产用的是 `docker-compose.prod.yml`，**未**设置 `ALLOW_DEV_TOKEN`。
      自测：`curl -o /dev/null -w "%{http_code}" -H "Authorization: Bearer dev_token_x" http://<host>:8000/api/v1/customers` 应为 **401**。
- [ ] 已修改初始管理员密码。
- [ ] `CORS_ALLOWED_ORIGINS` 仅含可信前端域名。
- [ ] 数据库端口未对公网暴露（或已加防火墙/安全组）。
- [ ] 反向代理启用 HTTPS（见下）。

---

## 5. 反向代理 / HTTPS（建议）

生产建议在 core_api（8000）前置 Nginx/Caddy 终止 TLS，并将前端与 `/api`、`/uploads` 统一到同一域名下，避免跨域与明文传输。`/uploads` 由 core_api 自带 `ServeDir` 提供。

---

## 6. 备份

- 数据库：对 `postgres_data_prod` 卷定期 `pg_dump`。
- 上传文件：备份 `uploads_data` 卷。

---

## 7. 前端部署（后续）

- **web_admin（Next.js）**：当前 `web_admin/Dockerfile` 为开发用途。生产建议改为 Next.js standalone 产物（`output: 'standalone'` + 多阶段构建 + `NODE_ENV=production`），并将 `NEXT_PUBLIC_API_URL` / `NEXTAUTH_URL` / `NEXTAUTH_SECRET` 经环境变量注入（勿硬编码）。
- **小程序**：在微信开发者工具中将 `config/index.js` 的 API 基址改为正式域名，关闭 `app.js` 的 `DEV_MODE_AUTO_LOGIN`，上传审核发布。
