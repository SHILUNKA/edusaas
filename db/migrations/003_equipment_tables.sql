-- Track C: Equipment / Device Management tables

CREATE TABLE IF NOT EXISTS equipment (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    hq_id UUID NOT NULL REFERENCES hqs(id) ON DELETE CASCADE,
    base_id UUID REFERENCES bases(id) ON DELETE SET NULL,
    name VARCHAR(200) NOT NULL,
    equipment_type VARCHAR(100) NOT NULL DEFAULT 'other', -- vr_headset, projector, tablet, other
    model_number VARCHAR(200),
    serial_number VARCHAR(200),
    status VARCHAR(30) NOT NULL DEFAULT 'idle', -- idle, in_use, fault, maintenance, retired
    purchased_at DATE,
    last_checked_at TIMESTAMPTZ,
    notes TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS equipment_usage_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    equipment_id UUID NOT NULL REFERENCES equipment(id) ON DELETE CASCADE,
    class_id UUID REFERENCES classes(id) ON DELETE SET NULL,
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    ended_at TIMESTAMPTZ,
    operated_by UUID REFERENCES users(id),
    notes TEXT
);

CREATE TABLE IF NOT EXISTS equipment_fault_reports (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    equipment_id UUID NOT NULL REFERENCES equipment(id) ON DELETE CASCADE,
    reported_by UUID REFERENCES users(id),
    description TEXT NOT NULL,
    severity VARCHAR(20) NOT NULL DEFAULT 'medium', -- low, medium, high, critical
    resolved_at TIMESTAMPTZ,
    resolved_by UUID REFERENCES users(id),
    resolution_notes TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_equipment_hq_id ON equipment(hq_id);
CREATE INDEX IF NOT EXISTS idx_equipment_base_id ON equipment(base_id);
CREATE INDEX IF NOT EXISTS idx_equipment_status ON equipment(status);
CREATE INDEX IF NOT EXISTS idx_equipment_fault_reports_equipment_id ON equipment_fault_reports(equipment_id);
CREATE INDEX IF NOT EXISTS idx_equipment_fault_reports_resolved ON equipment_fault_reports(resolved_at) WHERE resolved_at IS NULL;
