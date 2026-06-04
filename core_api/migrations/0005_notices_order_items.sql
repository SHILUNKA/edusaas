-- 0005_notices_order_items.sql
-- 补齐两张被代码引用、却在 init.sql 与所有旧迁移中均无定义的表：
--   - order_items : finance.rs/report.rs/workspace.rs 均查询（订单明细行）
--   - notices     : workspace.rs 写入、customer.rs 读取（基地公告）
-- 此前任何全新部署一旦命中这些端点都会运行时报 "relation does not exist"。

CREATE TABLE IF NOT EXISTS order_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    order_id UUID NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
    name VARCHAR(200) NOT NULL,
    quantity INT NOT NULL DEFAULT 1,
    unit_price_cents INT NOT NULL DEFAULT 0,
    total_price_cents INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_order_items_order_id ON order_items(order_id);

CREATE TABLE IF NOT EXISTS notices (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    hq_id UUID REFERENCES hqs(id),
    base_id UUID NOT NULL REFERENCES bases(id) ON DELETE CASCADE,
    title VARCHAR(200) NOT NULL,
    content TEXT NOT NULL,
    priority VARCHAR(20) NOT NULL DEFAULT 'normal',
    created_by UUID REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_notices_base_created ON notices(base_id, created_at DESC);
