/*
 * src/handlers/supply.rs
 * 职责: 总部-基地供应链管理 (P7: 迁移至 AppError)
 */
use axum::{
    extract::{Path, State},
    Json,
};
use uuid::Uuid;
use chrono::Utc;
use rand::Rng;

use super::{AppError, AppResult, AppState};
use crate::models::{
    Claims, HqProduct, SupplyOrder, CreateSupplyOrderPayload,
    UploadPaymentProofPayload, ShipOrderPayload,
    CreateProductPayload, UpdateProductPayload
};

// ── 本地查询辅助结构 ─────────────────────────────────────────────────────────

#[derive(sqlx::FromRow)]
struct ProductRow {
    name: String,
    price_cents: i32,
    stock_quantity: Option<i32>,
}

#[derive(sqlx::FromRow)]
struct OrderStatusRow {
    status: Option<String>,
}

#[derive(sqlx::FromRow)]
struct SupplyOrderItemRow {
    product_id: Uuid,
    quantity: i32,
}

#[derive(sqlx::FromRow)]
struct InventoryRow {
    product_id: Uuid,
    quantity: i32,
    last_updated_at: Option<chrono::DateTime<Utc>>,
    name: String,
    sku: Option<String>,
    image_url: Option<String>,
    product_type: String,
}

#[derive(sqlx::FromRow)]
struct InventoryLogRow {
    id: Uuid,
    change_amount: i32,
    reason: Option<String>,
    created_at: Option<chrono::DateTime<Utc>>,
    product_name: String,
    sku: Option<String>,
    image_url: Option<String>,
}

// ── 基地端：浏览商城 & 采购 ─────────────────────────────────────────────────

pub async fn get_hq_products_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<HqProduct>>> {
    if let Some(_base_id) = claims.base_id {
        let products = sqlx::query_as::<_, HqProduct>(
            "SELECT id, name, sku, type, price_cents, stock_quantity, image_url, is_active FROM hq_products WHERE hq_id = $1 AND is_active = true ORDER BY created_at DESC"
        )
        .bind(claims.hq_id)
        .fetch_all(&state.db_pool).await?;
        return Ok(Json(products));
    }

    let products = sqlx::query_as::<_, HqProduct>(
        "SELECT id, name, sku, type, price_cents, stock_quantity, image_url, is_active FROM hq_products WHERE hq_id = $1 ORDER BY is_active DESC, created_at DESC"
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool).await?;

    Ok(Json(products))
}

pub async fn create_supply_order_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateSupplyOrderPayload>,
) -> AppResult<Json<serde_json::Value>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    if payload.items.is_empty() {
        return Err(AppError::BadRequest("items cannot be empty".to_string()));
    }

    let mut tx = state.db_pool.begin().await?;
    let mut total_amount_cents = 0;
    let mut order_items_data = Vec::new();

    for item in &payload.items {
        let product = sqlx::query_as::<_, ProductRow>(
            "SELECT name, price_cents, stock_quantity FROM hq_products WHERE id = $1 AND is_active = true FOR UPDATE"
        )
        .bind(item.product_id)
        .fetch_optional(&mut *tx).await?;

        let product = product.ok_or_else(|| AppError::BadRequest(format!("product {} not found or inactive", item.product_id)))?;

        if product.stock_quantity.unwrap_or(0) < item.quantity {
            return Err(AppError::Conflict("insufficient stock".to_string()));
        }

        let item_total = product.price_cents * item.quantity;
        total_amount_cents += item_total;

        sqlx::query("UPDATE hq_products SET stock_quantity = stock_quantity - $1 WHERE id = $2")
            .bind(item.quantity).bind(item.product_id)
            .execute(&mut *tx).await?;

        order_items_data.push((item.product_id, product.name, item.quantity, product.price_cents));
    }

    let base_code = sqlx::query_scalar::<_, Option<String>>("SELECT code FROM bases WHERE id = $1")
        .bind(base_id).fetch_one(&mut *tx).await.unwrap_or_default()
        .unwrap_or("XXX".to_string());

    let date_str = Utc::now().format("%y%m%d").to_string();
    let rand_suffix: String = rand::thread_rng().sample_iter(&rand::distributions::Alphanumeric).take(4).map(char::from).collect();
    let order_no = format!("PUR-{}-{}-{}", base_code, date_str, rand_suffix).to_uppercase();

    let order_id = sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO supply_orders (hq_id, base_id, order_no, total_amount_cents, status)
        VALUES ($1, $2, $3, $4, 'pending_payment')
        RETURNING id
        "#
    )
    .bind(claims.hq_id).bind(base_id).bind(&order_no).bind(total_amount_cents)
    .fetch_one(&mut *tx).await?;

    for (p_id, p_name, qty, price) in order_items_data {
        sqlx::query(
            "INSERT INTO supply_order_items (supply_order_id, product_id, product_name, quantity, unit_price_cents) VALUES ($1, $2, $3, $4, $5)"
        )
        .bind(order_id).bind(p_id).bind(p_name).bind(qty).bind(price)
        .execute(&mut *tx).await?;
    }

    tx.commit().await?;
    Ok(Json(serde_json::json!({ "success": true, "order_id": order_id })))
}

pub async fn upload_payment_proof_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(order_id): Path<Uuid>,
    Json(payload): Json<UploadPaymentProofPayload>,
) -> AppResult<Json<serde_json::Value>> {
    let result = sqlx::query(
        "UPDATE supply_orders SET payment_proof_url = $1, updated_at = NOW() WHERE id = $2 AND base_id = $3 AND status = 'pending_payment'"
    )
    .bind(payload.proof_url).bind(order_id).bind(claims.base_id)
    .execute(&state.db_pool).await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("order not found or not in pending_payment status".to_string()));
    }
    Ok(Json(serde_json::json!({ "success": true })))
}

// ── 总部端：审核与履约 ───────────────────────────────────────────────────────

pub async fn get_all_supply_orders_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<SupplyOrder>>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin" || r == "role.hq.finance") {
        return Err(AppError::Forbidden("hq.admin or hq.finance required".to_string()));
    }

    let orders = sqlx::query_as::<_, SupplyOrder>(
        r#"
        SELECT
            o.id, o.order_no, o.base_id, o.total_amount_cents, o.status,
            o.payment_proof_url, o.logistics_info, o.created_at,
            b.name as base_name,
            (SELECT STRING_AGG(product_name || ' x' || quantity, ', ') FROM supply_order_items WHERE supply_order_id = o.id) as items_summary
        FROM supply_orders o
        LEFT JOIN bases b ON o.base_id = b.id
        WHERE o.hq_id = $1
        ORDER BY o.created_at DESC
        "#
    )
    .bind(claims.hq_id).fetch_all(&state.db_pool).await?;

    Ok(Json(orders))
}

pub async fn confirm_supply_payment_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(order_id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin" || r == "role.hq.finance") {
        return Err(AppError::Forbidden("hq.admin or hq.finance required".to_string()));
    }

    sqlx::query("UPDATE supply_orders SET status = 'paid', updated_at = NOW() WHERE id = $1 AND hq_id = $2")
        .bind(order_id).bind(claims.hq_id).execute(&state.db_pool).await?;

    Ok(Json(serde_json::json!({ "success": true, "status": "paid" })))
}

pub async fn ship_supply_order_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(order_id): Path<Uuid>,
    Json(payload): Json<ShipOrderPayload>,
) -> AppResult<Json<serde_json::Value>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("hq.admin required".to_string()));
    }

    sqlx::query("UPDATE supply_orders SET status = 'shipped', logistics_info = $1, updated_at = NOW() WHERE id = $2 AND hq_id = $3")
        .bind(payload.logistics_info).bind(order_id).bind(claims.hq_id)
        .execute(&state.db_pool).await?;

    Ok(Json(serde_json::json!({ "success": true, "status": "shipped" })))
}

pub async fn create_product_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateProductPayload>,
) -> AppResult<Json<serde_json::Value>> {
    sqlx::query(
        "INSERT INTO hq_products (hq_id, name, sku, type, price_cents, stock_quantity, image_url, is_active) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"
    )
    .bind(claims.hq_id).bind(payload.name).bind(payload.sku).bind(payload.type_)
    .bind(payload.price_cents).bind(payload.stock_quantity).bind(payload.image_url).bind(payload.is_active)
    .execute(&state.db_pool).await?;

    Ok(Json(serde_json::json!({ "success": true })))
}

pub async fn update_product_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateProductPayload>,
) -> AppResult<Json<serde_json::Value>> {
    sqlx::query(
        r#"
        UPDATE hq_products
        SET
            name = COALESCE($1, name),
            sku = COALESCE($2, sku),
            type = COALESCE($3, type),
            price_cents = COALESCE($4, price_cents),
            stock_quantity = COALESCE($5, stock_quantity),
            image_url = COALESCE($6, image_url),
            is_active = COALESCE($7, is_active)
        WHERE id = $8 AND hq_id = $9
        "#
    )
    .bind(payload.name).bind(payload.sku).bind(payload.type_)
    .bind(payload.price_cents).bind(payload.stock_quantity)
    .bind(payload.image_url).bind(payload.is_active).bind(id).bind(claims.hq_id)
    .execute(&state.db_pool).await?;

    Ok(Json(serde_json::json!({ "success": true })))
}

pub async fn get_base_supply_orders_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<SupplyOrder>>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let orders = sqlx::query_as::<_, SupplyOrder>(
        r#"
        SELECT
            o.id, o.order_no, o.base_id, o.total_amount_cents, o.status,
            o.payment_proof_url, o.logistics_info, o.created_at,
            b.name as base_name,
            (SELECT STRING_AGG(product_name || ' x' || quantity, ', ') FROM supply_order_items WHERE supply_order_id = o.id) as items_summary
        FROM supply_orders o
        LEFT JOIN bases b ON o.base_id = b.id
        WHERE o.base_id = $1
        ORDER BY o.created_at DESC
        "#
    )
    .bind(base_id).fetch_all(&state.db_pool).await?;

    Ok(Json(orders))
}

pub async fn get_base_inventory_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<serde_json::Value>>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let items = sqlx::query_as::<_, InventoryRow>(
        r#"
        SELECT
            i.product_id, i.quantity, i.last_updated_at,
            p.name, p.sku, p.image_url, p.type::text as product_type
        FROM base_inventory i
        JOIN hq_products p ON i.product_id = p.id
        WHERE i.base_id = $1
        ORDER BY i.quantity ASC
        "#,
    )
    .bind(base_id).fetch_all(&state.db_pool).await?;

    let result = items.into_iter().map(|item| serde_json::json!({
        "product_id": item.product_id,
        "name": item.name,
        "sku": item.sku,
        "image_url": item.image_url,
        "type": item.product_type,
        "quantity": item.quantity,
        "last_updated_at": item.last_updated_at
    })).collect();

    Ok(Json(result))
}

pub async fn consume_inventory_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(product_id): Path<Uuid>,
    Json(payload): Json<crate::models::ConsumeInventoryPayload>,
) -> AppResult<Json<serde_json::Value>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    if payload.quantity <= 0 {
        return Err(AppError::BadRequest("quantity must be positive".to_string()));
    }

    let mut tx = state.db_pool.begin().await?;

    let current_qty: i32 = sqlx::query_scalar::<_, i32>(
        "SELECT quantity FROM base_inventory WHERE base_id = $1 AND product_id = $2 FOR UPDATE"
    )
    .bind(base_id).bind(product_id)
    .fetch_optional(&mut *tx).await?
    .ok_or_else(|| AppError::NotFound("inventory item not found".to_string()))?;

    if current_qty < payload.quantity {
        return Err(AppError::Conflict("insufficient inventory".to_string()));
    }

    sqlx::query("UPDATE base_inventory SET quantity = quantity - $1, last_updated_at = NOW() WHERE base_id = $2 AND product_id = $3")
        .bind(payload.quantity).bind(base_id).bind(product_id)
        .execute(&mut *tx).await?;

    sqlx::query("INSERT INTO inventory_logs (base_id, product_id, change_amount, reason) VALUES ($1, $2, $3, $4)")
        .bind(base_id).bind(product_id).bind(-payload.quantity).bind(&payload.reason)
        .execute(&mut *tx).await?;

    tx.commit().await?;
    Ok(Json(serde_json::json!({ "success": true })))
}

pub async fn get_inventory_logs_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<serde_json::Value>>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let logs = sqlx::query_as::<_, InventoryLogRow>(
        r#"
        SELECT
            l.id, l.change_amount, l.reason, l.created_at,
            p.name as product_name, p.sku, p.image_url
        FROM inventory_logs l
        JOIN hq_products p ON l.product_id = p.id
        WHERE l.base_id = $1
        ORDER BY l.created_at DESC
        LIMIT 100
        "#,
    )
    .bind(base_id).fetch_all(&state.db_pool).await?;

    let result = logs.into_iter().map(|log| serde_json::json!({
        "id": log.id,
        "product_name": log.product_name,
        "sku": log.sku,
        "image_url": log.image_url,
        "change_amount": log.change_amount,
        "reason": log.reason,
        "created_at": log.created_at
    })).collect();

    Ok(Json(result))
}

pub async fn receive_supply_order_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(order_id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;
    let mut tx = state.db_pool.begin().await?;

    let order = sqlx::query_as::<_, OrderStatusRow>(
        "SELECT status FROM supply_orders WHERE id = $1 AND base_id = $2 FOR UPDATE"
    )
    .bind(order_id).bind(base_id)
    .fetch_optional(&mut *tx).await?;

    match order {
        Some(o) if o.status.as_deref() == Some("shipped") => {},
        _ => return Err(AppError::BadRequest("order not in shipped status".to_string())),
    }

    let items = sqlx::query_as::<_, SupplyOrderItemRow>(
        "SELECT product_id, quantity FROM supply_order_items WHERE supply_order_id = $1"
    )
    .bind(order_id)
    .fetch_all(&mut *tx).await?;

    for item in items {
        sqlx::query(
            r#"
            INSERT INTO base_inventory (base_id, product_id, quantity)
            VALUES ($1, $2, $3)
            ON CONFLICT (base_id, product_id)
            DO UPDATE SET quantity = base_inventory.quantity + EXCLUDED.quantity, last_updated_at = NOW()
            "#,
        )
        .bind(base_id).bind(item.product_id).bind(item.quantity)
        .execute(&mut *tx).await?;
    }

    sqlx::query("UPDATE supply_orders SET status = 'completed', updated_at = NOW() WHERE id = $1")
        .bind(order_id).execute(&mut *tx).await?;

    tx.commit().await?;
    Ok(Json(serde_json::json!({ "success": true })))
}

pub async fn restock_inventory_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(product_id): Path<Uuid>,
    Json(payload): Json<crate::models::ConsumeInventoryPayload>,
) -> AppResult<Json<serde_json::Value>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    if payload.quantity <= 0 {
        return Err(AppError::BadRequest("quantity must be positive".to_string()));
    }

    let mut tx = state.db_pool.begin().await?;

    sqlx::query(
        r#"
        INSERT INTO base_inventory (base_id, product_id, quantity)
        VALUES ($1, $2, $3)
        ON CONFLICT (base_id, product_id)
        DO UPDATE SET quantity = base_inventory.quantity + EXCLUDED.quantity, last_updated_at = NOW()
        "#,
    )
    .bind(base_id).bind(product_id).bind(payload.quantity)
    .execute(&mut *tx).await?;

    sqlx::query("INSERT INTO inventory_logs (base_id, product_id, change_amount, reason) VALUES ($1, $2, $3, $4)")
        .bind(base_id).bind(product_id).bind(payload.quantity).bind(&payload.reason)
        .execute(&mut *tx).await?;

    tx.commit().await?;
    Ok(Json(serde_json::json!({ "success": true })))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post, put};
    axum::Router::new()
        .route("/api/v1/supply/products", get(get_hq_products_handler).post(create_product_handler))
        .route("/api/v1/supply/products/:id", put(update_product_handler))
        .route("/api/v1/supply/orders", post(create_supply_order_handler).get(get_base_supply_orders_handler))
        .route("/api/v1/supply/orders/:id/payment", post(upload_payment_proof_handler))
        .route("/api/v1/supply/orders/:id/receive", put(receive_supply_order_handler))
        .route("/api/v1/base/inventory", get(get_base_inventory_handler))
        .route("/api/v1/base/inventory/:id/consume", post(consume_inventory_handler))
        .route("/api/v1/base/inventory/logs", get(get_inventory_logs_handler))
        .route("/api/v1/base/inventory/:id/restock", post(restock_inventory_handler))
        .route("/api/v1/hq/supply/orders", get(get_all_supply_orders_handler))
        .route("/api/v1/hq/supply/orders/:id/confirm", put(confirm_supply_payment_handler))
        .route("/api/v1/hq/supply/orders/:id/ship", put(ship_supply_order_handler))
}
