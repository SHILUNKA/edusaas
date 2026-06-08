/*
 * src/handlers/finance/wechat_pay.rs
 * 职责: 微信支付网关集成 (P7: 迁移至 AppError)
 */
use axum::{
    extract::State,
    Json,
};
use uuid::Uuid;

use crate::handlers::{AppError, AppResult, AppState};
use crate::models::{Claims, CreatePrepayPayload, PrepayResponse};

#[derive(sqlx::FromRow)]
struct OrderForPrepay {
    order_no: String,
    total_amount_cents: i32,
    customer_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
struct OrderPayRow {
    id: Uuid,
    total_amount_cents: i32,
    paid_amount_cents: i32,
}

pub async fn create_prepay_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreatePrepayPayload>,
) -> AppResult<Json<PrepayResponse>> {
    use std::env;
    use std::time::{SystemTime, UNIX_EPOCH};

    let mch_id = env::var("WECHAT_MCH_ID").unwrap_or_default();
    let app_id = env::var("WECHAT_APP_ID").unwrap_or_default();
    let api_key = env::var("WECHAT_API_KEY").unwrap_or_default();
    let notify_url = env::var("WECHAT_NOTIFY_URL")
        .unwrap_or_else(|_| "https://api.example.com/api/v1/payment/notify".to_string());

    if mch_id.is_empty() || app_id.is_empty() || api_key.is_empty() {
        tracing::error!("WeChat Pay credentials not configured");
        return Err(AppError::Internal("WeChat Pay credentials not configured".to_string()));
    }

    let order = sqlx::query_as::<_, OrderForPrepay>(
        "SELECT order_no, total_amount_cents, customer_id FROM orders WHERE id = $1 AND hq_id = $2"
    )
    .bind(payload.order_id).bind(claims.hq_id)
    .fetch_optional(&state.db_pool).await?
    .ok_or_else(|| AppError::NotFound("order not found".to_string()))?;

    let openid: Option<String> = if let Some(customer_id) = order.customer_id {
        sqlx::query_scalar::<_, String>(
            "SELECT wechat_openid FROM customers WHERE id = $1"
        )
        .bind(customer_id)
        .fetch_optional(&state.db_pool).await.unwrap_or(None)
    } else {
        None
    };

    let openid = openid.ok_or_else(|| {
        tracing::error!("Customer has no WeChat openid for order {}", payload.order_id);
        AppError::BadRequest("customer has no WeChat openid".to_string())
    })?;

    let description = payload.description.unwrap_or_else(|| "课程支付".to_string());
    let nonce_str = Uuid::new_v4().to_string().replace('-', "");
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().to_string();

    let xml_body = format!(
        r#"<xml>
<appid>{app_id}</appid>
<mch_id>{mch_id}</mch_id>
<nonce_str>{nonce_str}</nonce_str>
<body>{description}</body>
<out_trade_no>{order_no}</out_trade_no>
<total_fee>{total_fee}</total_fee>
<spbill_create_ip>127.0.0.1</spbill_create_ip>
<notify_url>{notify_url}</notify_url>
<trade_type>JSAPI</trade_type>
<openid>{openid}</openid>
<sign>{sign}</sign>
</xml>"#,
        app_id = app_id,
        mch_id = mch_id,
        nonce_str = nonce_str,
        description = description,
        order_no = order.order_no,
        total_fee = order.total_amount_cents,
        notify_url = notify_url,
        openid = openid,
        sign = compute_hmac_sha256_sign(&[
            ("appid", &app_id), ("body", &description),
            ("mch_id", &mch_id), ("nonce_str", &nonce_str),
            ("notify_url", &notify_url), ("openid", &openid),
            ("out_trade_no", &order.order_no),
            ("spbill_create_ip", "127.0.0.1"),
            ("total_fee", &order.total_amount_cents.to_string()),
            ("trade_type", "JSAPI"),
        ], &api_key),
    );

    let response = state.http_client
        .post("https://api.mch.weixin.qq.com/pay/unifiedorder")
        .header("Content-Type", "application/xml")
        .body(xml_body)
        .send().await
        .map_err(|e| AppError::Internal(format!("WeChat Pay API call failed: {}", e)))?;

    let body = response.text().await
        .map_err(|e| AppError::Internal(format!("WeChat Pay response read failed: {}", e)))?;

    let prepay_id = extract_xml_value(&body, "prepay_id").ok_or_else(|| {
        tracing::error!("WeChat Pay: no prepay_id in response: {}", body);
        AppError::Internal("WeChat Pay: no prepay_id in response".to_string())
    })?;

    let _ = sqlx::query(
        r#"
        INSERT INTO finance_payment_records (order_id, hq_id, base_id, amount_cents, channel, status, prepay_id, payer_name)
        VALUES ($1, $2, $3, $4, 'wechat_pay', 'PENDING', $5, 'WeChat Pay')
        ON CONFLICT DO NOTHING
        "#,
    )
    .bind(payload.order_id).bind(claims.hq_id).bind(claims.base_id)
    .bind(order.total_amount_cents).bind(&prepay_id)
    .execute(&state.db_pool).await;

    let package = format!("prepay_id={}", prepay_id);
    let pay_sign = compute_hmac_sha256_sign(&[
        ("appId", &app_id),
        ("nonceStr", &nonce_str),
        ("package", &package),
        ("signType", "MD5"),
        ("timeStamp", &timestamp),
    ], &api_key);

    Ok(Json(PrepayResponse {
        prepay_id,
        timestamp,
        nonce_str,
        package,
        sign_type: "HMAC-SHA256".to_string(),
        pay_sign,
    }))
}

pub async fn wechat_payment_notify_handler(
    State(state): State<AppState>,
    body: String,
) -> AppResult<String> {
    const FAIL_XML: &str = "<xml><return_code><![CDATA[FAIL]]></return_code><return_msg><![CDATA[failed]]></return_msg></xml>";
    const OK_XML: &str = "<xml><return_code><![CDATA[SUCCESS]]></return_code><return_msg><![CDATA[OK]]></return_msg></xml>";

    let api_key = std::env::var("WECHAT_API_KEY").unwrap_or_default();
    if api_key.is_empty() {
        tracing::error!("WeChat notify: WECHAT_API_KEY not configured");
        return Ok(FAIL_XML.to_string());
    }

    let fields = parse_xml_all_fields(&body);

    let result_code = fields.get("result_code").map(|s| s.as_str()).unwrap_or("");
    if result_code != "SUCCESS" {
        tracing::warn!("WeChat notify: result_code={}", result_code);
        return Ok(FAIL_XML.to_string());
    }

    let received_sign = fields.get("sign").cloned().unwrap_or_default();
    if received_sign.is_empty() || !verify_wechat_notify_signature(&fields, &received_sign, &api_key) {
        tracing::warn!("WeChat notify: signature verification failed");
        return Ok(FAIL_XML.to_string());
    }

    let out_trade_no = fields.get("out_trade_no").cloned().unwrap_or_default();
    let transaction_id = fields.get("transaction_id").cloned().unwrap_or_default();
    let total_fee_str = fields.get("total_fee").cloned().unwrap_or_default();
    let notified_fee: i32 = total_fee_str.parse().unwrap_or(0);

    if out_trade_no.is_empty() {
        tracing::warn!("WeChat notify: missing out_trade_no");
        return Ok(FAIL_XML.to_string());
    }

    // 幂等 + 原子:整段入账放进单事务,对 order 行 SELECT ... FOR UPDATE 串行化,
    // 防止微信重试导致 paid_amount_cents 重复累加。任一步出错回滚并返回 FAIL_XML
    // (微信会重试,重试因下方 PENDING 门控而幂等)。
    match apply_payment_notify(&state, &out_trade_no, &transaction_id, notified_fee).await {
        Ok(true) => {
            tracing::info!("WeChat Pay success: order={}, txn={}", out_trade_no, transaction_id);
            Ok(OK_XML.to_string())
        }
        Ok(false) => {
            // 订单不存在 / 金额不符:拒绝(语义与原行为一致)。
            Ok(FAIL_XML.to_string())
        }
        Err(e) => {
            tracing::error!("WeChat notify: apply payment failed for {}: {:?}", out_trade_no, e);
            Ok(FAIL_XML.to_string())
        }
    }
}

/// 在单事务内幂等地入账一笔微信支付回调。
/// 返回 Ok(true)=已确认(首次入账或重试均视为成功),Ok(false)=订单不存在/金额不符,
/// Err=DB 错误(已回滚)。
///
/// 幂等机制:对 order 行 FOR UPDATE 加锁串行化并发重试;仅当存在 PENDING 支付记录时
/// 才将其置 VERIFIED 并累加 paid_amount_cents——重试时记录已是 VERIFIED,命中 0 行,
/// 直接当作已处理成功返回,绝不重复累加。
async fn apply_payment_notify(
    state: &AppState,
    out_trade_no: &str,
    transaction_id: &str,
    notified_fee: i32,
) -> AppResult<bool> {
    let mut tx = state.db_pool.begin().await?;

    let order = sqlx::query_as::<_, OrderPayRow>(
        "SELECT id, total_amount_cents, paid_amount_cents FROM orders WHERE order_no = $1 FOR UPDATE",
    )
    .bind(out_trade_no)
    .fetch_optional(&mut *tx)
    .await?;

    let order = match order {
        Some(o) => o,
        None => {
            tracing::warn!("WeChat notify: order not found: {}", out_trade_no);
            return Ok(false);
        }
    };

    // 认领唯一一条 PENDING 支付记录;命中 0 行 = 已被先前回调处理过(幂等成功)。
    let claimed = sqlx::query(
        r#"
        UPDATE finance_payment_records
        SET status = 'VERIFIED', transaction_id = $1, notify_status = 'received'
        WHERE id = (
            SELECT id FROM finance_payment_records
            WHERE order_id = $2 AND status = 'PENDING'
            ORDER BY created_at ASC
            LIMIT 1
        )
        "#,
    )
    .bind(transaction_id)
    .bind(order.id)
    .execute(&mut *tx)
    .await?;

    if claimed.rows_affected() == 0 {
        tracing::info!("WeChat notify: order {} already processed (idempotent)", out_trade_no);
        tx.commit().await?;
        return Ok(true);
    }

    // 首次入账才校验金额(此时 paid_amount_cents 仍为累加前的值)。
    let expected = order.total_amount_cents - order.paid_amount_cents;
    if expected != notified_fee {
        tracing::warn!(
            "WeChat notify: amount mismatch for {}: expected={}, got={}",
            out_trade_no, expected, notified_fee
        );
        tx.rollback().await?; // 撤销上面的认领
        return Ok(false);
    }

    let new_status = sqlx::query_scalar::<_, String>(
        r#"
        UPDATE orders
        SET paid_amount_cents = paid_amount_cents + $1,
            status = CASE
                WHEN paid_amount_cents + $1 >= total_amount_cents THEN 'paid'::order_status
                ELSE 'partial_paid'::order_status
            END
        WHERE id = $2
        RETURNING status::TEXT
        "#,
    )
    .bind(notified_fee)
    .bind(order.id)
    .fetch_one(&mut *tx)
    .await?;

    // 付清才触发自动交付(会员/课时到账)。仍在同一事务内,且因 PENDING 门控只会
    // 执行一次——微信重试在上方 claimed==0 已提前幂等返回,绝不重复交付。
    if new_status == "paid" {
        super::fulfill_order(&mut tx, order.id).await?;
    }

    tx.commit().await?;
    Ok(true)
}

fn parse_xml_all_fields(xml: &str) -> std::collections::BTreeMap<String, String> {
    let mut map = std::collections::BTreeMap::new();
    let mut rest = xml;
    while let Some(open_start) = rest.find('<') {
        let after_open = &rest[open_start + 1..];
        if after_open.starts_with('/') || after_open.starts_with('?') || after_open.starts_with('!') {
            rest = &rest[open_start + 1..];
            continue;
        }
        let tag_end = match after_open.find('>') { Some(i) => i, None => break };
        let tag = &after_open[..tag_end];
        if tag == "xml" { rest = &after_open[tag_end + 1..]; continue; }
        let after_tag = &after_open[tag_end + 1..];
        let close_tag = format!("</{}>", tag);
        let close_pos = match after_tag.find(&close_tag) { Some(i) => i, None => { rest = after_tag; continue; } };
        let raw_value = &after_tag[..close_pos];
        let value = if raw_value.starts_with("<![CDATA[") && raw_value.ends_with("]]>") {
            raw_value[9..raw_value.len() - 3].to_string()
        } else { raw_value.to_string() };
        map.insert(tag.to_string(), value);
        rest = &after_tag[close_pos + close_tag.len()..];
    }
    map
}

fn verify_wechat_notify_signature(fields: &std::collections::BTreeMap<String, String>, received_sign: &str, api_key: &str) -> bool {
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;

    let query = fields.iter()
        .filter(|(k, v)| k.as_str() != "sign" && !v.is_empty())
        .map(|(k, v)| format!("{}={}", k, v))
        .collect::<Vec<_>>().join("&");
    let string_to_sign = format!("{}&key={}", query, api_key);

    let mut mac = HmacSha256::new_from_slice(api_key.as_bytes()).expect("HMAC can take key of any size");
    mac.update(string_to_sign.as_bytes());
    let computed = hex::encode(mac.finalize().into_bytes()).to_uppercase();
    let expected = received_sign.to_uppercase();
    if computed.len() != expected.len() { return false; }
    let mut diff = 0u8;
    for (a, b) in computed.as_bytes().iter().zip(expected.as_bytes().iter()) { diff |= a ^ b; }
    diff == 0
}

fn compute_hmac_sha256_sign(params: &[(&str, &str)], key: &str) -> String {
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    use std::collections::BTreeMap;
    type HmacSha256 = Hmac<Sha256>;

    let map: BTreeMap<&str, &str> = params.iter().cloned().collect();
    let query = map.iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| format!("{}={}", k, v))
        .collect::<Vec<_>>().join("&");

    let mut mac = HmacSha256::new_from_slice(key.as_bytes()).expect("HMAC can take key of any size");
    mac.update(query.as_bytes());
    hex::encode(mac.finalize().into_bytes()).to_uppercase()
}

fn extract_xml_value(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let cdata_open = format!("<{}><![CDATA[", tag);
    let cdata_close = "]]></";

    if let Some(start) = xml.find(&cdata_open) {
        let content_start = start + cdata_open.len();
        if let Some(end) = xml[content_start..].find(cdata_close) {
            return Some(xml[content_start..content_start + end].to_string());
        }
    }
    if let Some(start) = xml.find(&open) {
        let content_start = start + open.len();
        if let Some(end) = xml[content_start..].find(&close) {
            return Some(xml[content_start..content_start + end].to_string());
        }
    }
    None
}
