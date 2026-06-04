-- 0006_license_content_payments.sql
-- 补齐 License 内容中心（Track B）、微信支付（Track A）及若干被代码引用却未落库的列/表。
-- 这些功能在重构路线中属"可降级/插件化"的重型模块，此处先补全 schema 以保证可编译可运行。

-- 1. bases: License 授权字段
ALTER TABLE bases ADD COLUMN IF NOT EXISTS license_tier VARCHAR(20) NOT NULL DEFAULT 'STANDARD';
ALTER TABLE bases ADD COLUMN IF NOT EXISTS auth_start_date DATE;
ALTER TABLE bases ADD COLUMN IF NOT EXISTS auth_end_date DATE;

-- 2. 内容包表（总部下发给基地的课程/VR素材/活动SOP）
CREATE TABLE IF NOT EXISTS content_packages (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    hq_id UUID NOT NULL REFERENCES hqs(id) ON DELETE CASCADE,
    name VARCHAR(200) NOT NULL,
    description TEXT,
    package_type VARCHAR(50) NOT NULL,
    tier_required VARCHAR(20) NOT NULL DEFAULT 'STANDARD',
    file_url TEXT,
    cover_url TEXT,
    is_active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_content_packages_hq ON content_packages(hq_id);

-- 3. 基地内容授权表
CREATE TABLE IF NOT EXISTS base_content_access (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    base_id UUID NOT NULL REFERENCES bases(id) ON DELETE CASCADE,
    package_id UUID NOT NULL REFERENCES content_packages(id) ON DELETE CASCADE,
    granted_by UUID REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (base_id, package_id)
);

-- 4. 微信支付：预支付单号 / 微信交易号 / 回调状态
ALTER TABLE finance_payment_records ADD COLUMN IF NOT EXISTS prepay_id VARCHAR(128);
ALTER TABLE finance_payment_records ADD COLUMN IF NOT EXISTS transaction_id VARCHAR(128);
ALTER TABLE finance_payment_records ADD COLUMN IF NOT EXISTS notify_status VARCHAR(32);

-- 5. 报销凭证图片
ALTER TABLE expenses ADD COLUMN IF NOT EXISTS proof_image_url TEXT;

-- 6. 客户创建人（销售归属/业绩统计 JOIN 用）
ALTER TABLE customers ADD COLUMN IF NOT EXISTS created_by UUID REFERENCES users(id);
