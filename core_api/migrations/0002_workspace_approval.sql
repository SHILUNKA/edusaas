-- 0002_workspace_approval.sql
-- 老板工作台审批相关字段与表。
-- 由 db/migrations/002_workspace_tables.sql 收敛而来，ALTER 改为 IF NOT EXISTS，
-- 新表改为 CREATE TABLE IF NOT EXISTS，索引 IF NOT EXISTS —— 完全幂等。

-- 1. 支出/报销审批字段
ALTER TABLE expenses ADD COLUMN IF NOT EXISTS status VARCHAR(20) DEFAULT 'pending';
ALTER TABLE expenses ADD COLUMN IF NOT EXISTS approved_by UUID REFERENCES users(id);
ALTER TABLE expenses ADD COLUMN IF NOT EXISTS approved_at TIMESTAMPTZ;
ALTER TABLE expenses ADD COLUMN IF NOT EXISTS rejection_reason TEXT;

-- 2. 订单折扣审批字段（默认 approved 兼容旧数据）
ALTER TABLE orders ADD COLUMN IF NOT EXISTS approval_status VARCHAR(20) DEFAULT 'approved';
ALTER TABLE orders ADD COLUMN IF NOT EXISTS approved_by UUID REFERENCES users(id);
ALTER TABLE orders ADD COLUMN IF NOT EXISTS approved_at TIMESTAMPTZ;

-- 3. 请假申请表
CREATE TABLE IF NOT EXISTS leave_requests (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    hq_id UUID NOT NULL REFERENCES hqs(id),
    base_id UUID NOT NULL REFERENCES bases(id),
    user_id UUID NOT NULL REFERENCES users(id),
    type VARCHAR(50) NOT NULL,
    start_time TIMESTAMPTZ NOT NULL,
    end_time TIMESTAMPTZ NOT NULL,
    reason TEXT,
    status VARCHAR(20) DEFAULT 'pending',
    approved_by UUID REFERENCES users(id),
    approved_at TIMESTAMPTZ,
    rejection_reason TEXT,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW()
);

-- 4. 退费申请表
CREATE TABLE IF NOT EXISTS refund_requests (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    hq_id UUID NOT NULL REFERENCES hqs(id),
    base_id UUID NOT NULL REFERENCES bases(id),
    order_id UUID NOT NULL REFERENCES orders(id),
    participant_id UUID REFERENCES participants(id),
    amount_cents INT NOT NULL,
    reason TEXT NOT NULL,
    status VARCHAR(20) DEFAULT 'pending',
    approved_by UUID REFERENCES users(id),
    approved_at TIMESTAMPTZ,
    rejection_reason TEXT,
    created_by UUID NOT NULL REFERENCES users(id),
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW()
);

-- 索引
CREATE INDEX IF NOT EXISTS idx_expenses_status ON expenses(base_id, status);
CREATE INDEX IF NOT EXISTS idx_orders_approval_status ON orders(base_id, approval_status);
CREATE INDEX IF NOT EXISTS idx_leave_requests_status ON leave_requests(base_id, status);
CREATE INDEX IF NOT EXISTS idx_refund_requests_status ON refund_requests(base_id, status);
