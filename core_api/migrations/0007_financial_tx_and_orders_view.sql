-- 0007_financial_tx_and_orders_view.sql
-- 补齐仅在「字符串查询」（非 sqlx 宏，故编译期不校验）中被引用、却在任何 schema 文件中均无定义的对象：
--   - financial_transactions : 复式记账流水表（membership.rs 卖卡、enrollment.rs 消课写入）
--   - income_orders          : 订单详情视图（customer.rs 查询 C 端订单 SELECT * FROM income_orders）
--   - orders.invoice_no / invoice_url : finance.rs 订单查询引用的发票字段
-- 此前全新部署一旦走到「卖会员卡 / 消课 / C端查订单 / 财务订单列表」都会运行时 500。

-- 1. 订单发票字段
ALTER TABLE orders ADD COLUMN IF NOT EXISTS invoice_no VARCHAR(100);
ALTER TABLE orders ADD COLUMN IF NOT EXISTS invoice_url TEXT;

-- 2. 复式记账流水
CREATE TABLE IF NOT EXISTS financial_transactions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    hq_id UUID NOT NULL REFERENCES hqs(id),
    base_id UUID REFERENCES bases(id),
    amount_in_cents INT NOT NULL,
    transaction_type VARCHAR(30) NOT NULL,   -- income / usage / expense / refund ...
    category VARCHAR(50) NOT NULL,           -- membership_sale / course_revenue ...
    related_entity_id UUID,
    description TEXT,
    created_by UUID REFERENCES users(id),
    debit_subject VARCHAR(50),               -- 借方科目
    credit_subject VARCHAR(50),              -- 贷方科目
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_financial_transactions_base ON financial_transactions(base_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_financial_transactions_hq ON financial_transactions(hq_id, created_at DESC);

-- 3. 订单详情视图（列名严格对齐 models.rs::OrderDetail，供 SELECT * 映射）
--    额外暴露 customer_id / base_id / hq_id 供调用方 WHERE 过滤。
CREATE OR REPLACE VIEW income_orders AS
SELECT
    o.id,
    o.order_no,
    o.type::TEXT      AS type_,
    o.status::TEXT    AS status,
    c.name            AS customer_name,
    o.contact_name,
    o.event_date,
    COALESCE(o.expected_attendees, 0) AS expected_attendees,
    o.total_amount_cents,
    o.paid_amount_cents,
    o.created_at,
    CASE
        WHEN o.status = 'paid' THEN 'paid'
        WHEN o.paid_amount_cents > 0 THEN 'partial'
        ELSE 'unpaid'
    END               AS payment_status,
    u.full_name       AS sales_name,
    o.invoice_status,
    o.contract_url,
    o.invoice_no,
    o.invoice_url,
    o.customer_id,
    o.base_id,
    o.hq_id
FROM orders o
LEFT JOIN customers c ON o.customer_id = c.id
LEFT JOIN users u ON o.sales_id = u.id;
