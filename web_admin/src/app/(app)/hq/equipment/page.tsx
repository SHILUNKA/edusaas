/*
 * 总部管理: 设备总览 (Track C)
 * 跨基地查看所有教学硬件状态
 */
'use client';

import { useState, useEffect } from 'react';
import { useSession } from 'next-auth/react';
import { API_BASE_URL } from '@/lib/config';
import { Monitor, AlertTriangle, CheckCircle, Wrench, Package } from 'lucide-react';
import { SoftPageContainer, SoftHeader, SoftCard } from '@/components/ui/SoftUI';
import { SOFT_COLORS } from '@/lib/softui-theme';

const STATUS_CONFIG = {
    idle:        { label: '空闲', color: 'bg-green-100 text-green-700', dot: 'bg-green-500' },
    in_use:      { label: '使用中', color: 'bg-blue-100 text-blue-700', dot: 'bg-blue-500' },
    fault:       { label: '故障', color: 'bg-red-100 text-red-700', dot: 'bg-red-500' },
    maintenance: { label: '维护中', color: 'bg-amber-100 text-amber-700', dot: 'bg-amber-500' },
    retired:     { label: '已退役', color: 'bg-gray-100 text-gray-500', dot: 'bg-gray-400' },
};

const TYPE_LABELS: Record<string, string> = {
    vr_headset: 'VR头显',
    projector: '投影仪',
    tablet: '平板',
    speaker: '音响',
    other: '其他',
};

interface Equipment {
    id: string;
    name: string;
    equipment_type: string;
    serial_number: string | null;
    status: string;
    base_name: string | null;
    fault_count: number;
    last_checked_at: string | null;
}

interface EquipmentStats {
    total: number;
    idle: number;
    in_use: number;
    fault: number;
    maintenance: number;
}

export default function HqEquipmentPage() {
    const { data: session } = useSession();
    const token = (session?.user as any)?.rawToken;
    const API = API_BASE_URL;

    const [equipment, setEquipment] = useState<Equipment[]>([]);
    const [stats, setStats] = useState<EquipmentStats | null>(null);
    const [statusFilter, setStatusFilter] = useState('all');

    useEffect(() => {
        if (!token) return;
        Promise.all([
            fetch(`${API}/hq/equipment`, { headers: { Authorization: `Bearer ${token}` } }).then(r => r.ok ? r.json() : []),
            fetch(`${API}/hq/equipment/stats`, { headers: { Authorization: `Bearer ${token}` } }).then(r => r.ok ? r.json() : null),
        ]).then(([eq, st]) => { setEquipment(eq); setStats(st); });
    }, [token]);

    const filtered = statusFilter === 'all' ? equipment : equipment.filter(e => e.status === statusFilter);

    return (
        <SoftPageContainer>
            <SoftHeader
                title="设备总览"
                subtitle="监控所有基地教学硬件的运行状态"
                icon={<Monitor size={32} style={{ color: SOFT_COLORS.softBlue }} />}
                variant="blue"
            />

            {stats && (
                <div className="grid grid-cols-2 md:grid-cols-5 gap-4 mb-6">
                    {[
                        { key: 'total', label: '设备总数', value: stats.total, icon: Package, color: 'text-gray-700' },
                        { key: 'idle', label: '空闲', value: stats.idle, icon: CheckCircle, color: 'text-green-600' },
                        { key: 'in_use', label: '使用中', value: stats.in_use, icon: Monitor, color: 'text-blue-600' },
                        { key: 'fault', label: '故障', value: stats.fault, icon: AlertTriangle, color: 'text-red-600' },
                        { key: 'maintenance', label: '维护中', value: stats.maintenance, icon: Wrench, color: 'text-amber-600' },
                    ].map(s => {
                        const Icon = s.icon;
                        return (
                            <SoftCard key={s.key} variant="white" padding="sm" hover
                                className={`cursor-pointer ${statusFilter === s.key ? 'ring-2 ring-blue-400' : ''}`}
                                onClick={() => setStatusFilter(statusFilter === s.key ? 'all' : s.key)}>
                                <Icon size={18} className={`mb-2 ${s.color}`} />
                                <div className={`text-2xl font-bold ${s.color}`}>{s.value}</div>
                                <div className="text-xs text-gray-400 mt-1">{s.label}</div>
                            </SoftCard>
                        );
                    })}
                </div>
            )}

            <div className="bg-white rounded-2xl shadow-sm border border-gray-100 overflow-hidden">
                <table className="w-full text-sm">
                    <thead className="bg-gray-50 border-b border-gray-100">
                        <tr>
                            {['设备名称', '类型', '序列号', '所在基地', '状态', '故障数', '最后检查'].map(h => (
                                <th key={h} className="px-4 py-3 text-left text-xs font-bold text-gray-500 uppercase">{h}</th>
                            ))}
                        </tr>
                    </thead>
                    <tbody className="divide-y divide-gray-50">
                        {filtered.map(eq => {
                            const statusInfo = STATUS_CONFIG[eq.status as keyof typeof STATUS_CONFIG] || STATUS_CONFIG.idle;
                            return (
                                <tr key={eq.id} className="hover:bg-gray-50 transition-colors">
                                    <td className="px-4 py-3 font-medium text-gray-900">{eq.name}</td>
                                    <td className="px-4 py-3 text-gray-500">{TYPE_LABELS[eq.equipment_type] || eq.equipment_type}</td>
                                    <td className="px-4 py-3 font-mono text-xs text-gray-400">{eq.serial_number || '—'}</td>
                                    <td className="px-4 py-3 text-gray-600">{eq.base_name || '总部'}</td>
                                    <td className="px-4 py-3">
                                        <span className={`flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs font-bold w-fit ${statusInfo.color}`}>
                                            <span className={`w-1.5 h-1.5 rounded-full ${statusInfo.dot}`}></span>
                                            {statusInfo.label}
                                        </span>
                                    </td>
                                    <td className="px-4 py-3">
                                        {eq.fault_count > 0 ? (
                                            <span className="text-red-600 font-bold">{eq.fault_count} 个待处理</span>
                                        ) : (
                                            <span className="text-gray-400">无</span>
                                        )}
                                    </td>
                                    <td className="px-4 py-3 text-gray-400 text-xs">
                                        {eq.last_checked_at ? new Date(eq.last_checked_at).toLocaleDateString('zh-CN') : '未检查'}
                                    </td>
                                </tr>
                            );
                        })}
                        {filtered.length === 0 && (
                            <tr><td colSpan={7} className="px-4 py-12 text-center text-gray-400">暂无设备记录</td></tr>
                        )}
                    </tbody>
                </table>
            </div>
        </SoftPageContainer>
    );
}
