-- 0001_dashboard_tables.sql
-- 决策看板 / 现金流 / 流失追踪所需表与字段。
-- 由 db/migrations/001_dashboard_tables.sql 收敛而来，改为完全幂等，
-- 可被 sqlx::migrate! 在每次启动时安全应用（亦可手动重复执行）。

-- 1. 基地配置表
CREATE TABLE IF NOT EXISTS base_settings (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    base_id UUID NOT NULL UNIQUE REFERENCES bases(id) ON DELETE CASCADE,
    monthly_revenue_target_cents INT DEFAULT 30000000,
    approval_threshold_cents INT DEFAULT 500000,
    push_daily_summary BOOLEAN DEFAULT true,
    push_time TIME DEFAULT '10:00:00',
    dnd_start_time TIME DEFAULT '22:00:00',
    dnd_end_time TIME DEFAULT '08:00:00',
    overdue_warning_days INT DEFAULT 7,
    tob_large_order_threshold_cents INT DEFAULT 1000000,
    tob_ratio_target DECIMAL(3,2) DEFAULT 0.50,
    profit_margin_warning DECIMAL(3,2) DEFAULT 0.30,
    profit_margin_healthy DECIMAL(3,2) DEFAULT 0.50,
    created_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);

DROP TRIGGER IF EXISTS set_timestamp_base_settings ON base_settings;
CREATE TRIGGER set_timestamp_base_settings
    BEFORE UPDATE ON base_settings
    FOR EACH ROW
    EXECUTE PROCEDURE update_updated_at_column();

-- 2. 学员状态变更记录表（流失追踪）
CREATE TABLE IF NOT EXISTS participant_status_changes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    participant_id UUID NOT NULL REFERENCES participants(id) ON DELETE CASCADE,
    hq_id UUID NOT NULL REFERENCES hqs(id),
    base_id UUID REFERENCES bases(id),
    changed_from VARCHAR(20),
    changed_to VARCHAR(20) NOT NULL,
    reason VARCHAR(255),
    notes TEXT,
    changed_by UUID REFERENCES users(id),
    changed_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_participant_status_changes_participant
    ON participant_status_changes(participant_id);
CREATE INDEX IF NOT EXISTS idx_participant_status_changes_date
    ON participant_status_changes(changed_at);

-- 3. 现金账户表（现金流追踪）
CREATE TABLE IF NOT EXISTS finance_accounts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    hq_id UUID NOT NULL REFERENCES hqs(id),
    base_id UUID REFERENCES bases(id),
    account_type VARCHAR(20) NOT NULL,
    account_name VARCHAR(100) NOT NULL,
    balance_cents INT NOT NULL DEFAULT 0,
    is_active BOOLEAN DEFAULT true,
    created_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);

DROP TRIGGER IF EXISTS set_timestamp_finance_accounts ON finance_accounts;
CREATE TRIGGER set_timestamp_finance_accounts
    BEFORE UPDATE ON finance_accounts
    FOR EACH ROW
    EXECUTE PROCEDURE update_updated_at_column();
CREATE INDEX IF NOT EXISTS idx_finance_accounts_base
    ON finance_accounts(base_id) WHERE is_active = true;

-- 4. 现有表字段补齐（幂等）
ALTER TABLE customers ADD COLUMN IF NOT EXISTS customer_type VARCHAR(20) DEFAULT 'prospect';
ALTER TABLE customers ADD COLUMN IF NOT EXISTS lead_source VARCHAR(50);
ALTER TABLE customers ADD COLUMN IF NOT EXISTS last_contact_at TIMESTAMPTZ;
ALTER TABLE customers ADD COLUMN IF NOT EXISTS notes TEXT;
ALTER TABLE customers ADD COLUMN IF NOT EXISTS assigned_sales UUID REFERENCES users(id);
ALTER TABLE customers ADD COLUMN IF NOT EXISTS tags TEXT[];

ALTER TABLE participants ADD COLUMN IF NOT EXISTS is_active BOOLEAN DEFAULT true;

ALTER TABLE orders ADD COLUMN IF NOT EXISTS due_date DATE;
ALTER TABLE orders ADD COLUMN IF NOT EXISTS paid_date DATE;
ALTER TABLE orders ADD COLUMN IF NOT EXISTS progress_percentage INT DEFAULT 0;

-- 5. 索引
CREATE INDEX IF NOT EXISTS idx_orders_paid_date
    ON orders(paid_date) WHERE status IN ('paid', 'partial_paid');
CREATE INDEX IF NOT EXISTS idx_orders_event_date
    ON orders(event_date) WHERE type = 'b2b';
CREATE INDEX IF NOT EXISTS idx_orders_due_date
    ON orders(due_date) WHERE status IN ('pending', 'partial_paid');
CREATE INDEX IF NOT EXISTS idx_expenses_date
    ON expenses(expense_date);
CREATE INDEX IF NOT EXISTS idx_participants_active
    ON participants(is_active, created_at);
