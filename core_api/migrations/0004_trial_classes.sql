-- 0004_trial_classes.sql
-- 试听课管理表（获客转化漏斗 lead → 试听 → 报名 的关键一环）。
-- 由 db/migrations/add_trial_classes_table.sql 收敛而来，触发器改为幂等，
-- 并修正原文件 parent_satisfaction 的 CHECK 笔误（误写成 student_performance）。

CREATE TABLE IF NOT EXISTS trial_classes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    base_id UUID NOT NULL REFERENCES bases(id),
    lead_id UUID REFERENCES leads(id),

    student_name VARCHAR(100) NOT NULL,
    student_age INTEGER,
    student_grade VARCHAR(50),

    parent_name VARCHAR(100) NOT NULL,
    parent_phone VARCHAR(20) NOT NULL,
    parent_wechat VARCHAR(100),

    scheduled_at TIMESTAMPTZ NOT NULL,
    duration INTEGER DEFAULT 60,
    teacher_id UUID REFERENCES users(id),
    classroom VARCHAR(100),
    course_type VARCHAR(100),

    status VARCHAR(50) NOT NULL DEFAULT 'pending',

    feedback TEXT,
    student_performance INTEGER CHECK (student_performance >= 1 AND student_performance <= 5),
    parent_satisfaction INTEGER CHECK (parent_satisfaction >= 1 AND parent_satisfaction <= 5),
    conversion_intent VARCHAR(50),

    notes TEXT,
    created_by UUID REFERENCES users(id),
    created_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_trial_classes_base ON trial_classes(base_id);
CREATE INDEX IF NOT EXISTS idx_trial_classes_lead ON trial_classes(lead_id);
CREATE INDEX IF NOT EXISTS idx_trial_classes_status ON trial_classes(status);
CREATE INDEX IF NOT EXISTS idx_trial_classes_scheduled ON trial_classes(scheduled_at);
CREATE INDEX IF NOT EXISTS idx_trial_classes_teacher ON trial_classes(teacher_id);

DROP TRIGGER IF EXISTS update_trial_classes_updated_at ON trial_classes;
CREATE TRIGGER update_trial_classes_updated_at
    BEFORE UPDATE ON trial_classes
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at_column();
