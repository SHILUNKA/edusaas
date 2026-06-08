/*
 * src/main.rs (P3 - 路由注册模块化)
 * 每个业务域在各自的 handler 模块中声明 routes() / public_routes()，
 * main.rs 只负责组装、绑定状态、挂载中间件。
 */
use axum::{Router, http::Method};
use std::net::SocketAddr;
use std::env;
use dotenvy::dotenv;
use tower_http::trace::TraceLayer;
use tower_http::cors::CorsLayer;
use axum::http::header;
use tower_http::services::ServeDir;

mod handlers;
mod models;
mod middleware;
mod error;

use handlers::AppState;
use middleware::auth_middleware;

#[tokio::main]
async fn main() {
    dotenv().ok();
    tracing_subscriber::fmt::init();

    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let jwt_secret = env::var("JWT_SECRET").expect("JWT_SECRET must be set");
    let ai_api_url = env::var("AI_API_URL")
        .unwrap_or_else(|_| "http://edusaas_ai_api:8000".to_string());

    let cors_origins_str = env::var("CORS_ALLOWED_ORIGINS")
        .unwrap_or_else(|_| "http://localhost:3000".to_string());
    let allowed_origins: Vec<axum::http::HeaderValue> = cors_origins_str
        .split(',')
        .map(|s| s.trim().parse::<axum::http::HeaderValue>().expect("Invalid CORS origin"))
        .collect();

    let http_client = reqwest::Client::new();
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("Failed to connect to Postgres");

    println!("📦 Running database migrations...");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("Failed to run database migrations");
    println!("✅ Migrations success!");

    let app_state = AppState {
        db_pool: pool,
        jwt_secret,
        ai_api_url,
        http_client,
    };

    let cors = CorsLayer::new()
        .allow_origin(allowed_origins)
        .allow_methods([
            Method::GET, Method::POST, Method::OPTIONS,
            Method::PUT, Method::DELETE, Method::PATCH,
        ])
        .allow_headers([
            header::CONTENT_TYPE, header::AUTHORIZATION, header::ACCEPT, header::ORIGIN,
            header::COOKIE, header::USER_AGENT,
            header::ACCESS_CONTROL_REQUEST_HEADERS, header::ACCESS_CONTROL_REQUEST_METHOD,
        ])
        .allow_credentials(true)
        .max_age(std::time::Duration::from_secs(86400));

    // ── 公开路由（无需鉴权）────────────────────────────────────────
    let public_routes: Router<AppState> = Router::new()
        .merge(handlers::health::public_routes())
        .merge(handlers::auth::public_routes())
        .merge(handlers::customer_auth::public_routes())
        .merge(handlers::qrcode::public_routes())
        .merge(handlers::finance::public_routes());

    // ── 受保护路由（经过 auth_middleware）──────────────────────────
    let protected_routes: Router<AppState> = Router::new()
        // 基础资源
        .merge(handlers::base::routes())
        .merge(handlers::asset::routes())
        .merge(handlers::material::routes())
        .merge(handlers::room::routes())
        .merge(handlers::upload::routes())
        // 用户与人员
        .merge(handlers::user::routes())
        .merge(handlers::customer::routes())
        .merge(handlers::participant::routes())
        .merge(handlers::membership::routes())
        // 课程与排课
        .merge(handlers::course::routes())
        .merge(handlers::class::routes())
        .merge(handlers::enrollment::routes())
        .merge(handlers::teacher::routes())
        .merge(handlers::schedule_ai::routes())
        // 荣誉
        .merge(handlers::honor::routes())
        // 库存与采购
        .merge(handlers::stock::routes())
        .merge(handlers::procurement::routes())
        .merge(handlers::supply::routes())
        // 财务
        .merge(handlers::finance::routes())
        // 设备管理
        .merge(handlers::equipment::routes())
        // 总部仪表盘 & 内容中心
        .merge(handlers::hq::routes())
        .merge(handlers::staff::routes())
        .merge(handlers::report::routes())
        // 基地工作台
        .merge(handlers::dashboard::routes())
        .merge(handlers::workspace::routes())
        // 销售漏斗
        .merge(handlers::lead::routes())
        .merge(handlers::trial_class::routes())
        // 防伪码管理
        .merge(handlers::qrcode::routes())
        // C 端
        .merge(handlers::customer_auth::routes())
        .merge(handlers::customer_schedule::routes())
        .merge(handlers::customer_honor::routes())
        .route_layer(axum::middleware::from_fn_with_state(app_state.clone(), auth_middleware));

    let app = Router::new()
        .merge(public_routes)
        .merge(protected_routes)
        .nest_service("/uploads", ServeDir::new("uploads"))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(app_state);

    let addr = SocketAddr::from(([0, 0, 0, 0], 8000));
    tracing::info!("Listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
