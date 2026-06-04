/*
 * 基地管理: 设备管理 (Track C)
 * 查看设备状态 + 上报故障
 */
'use client';

import { useState, useEffect, FormEvent } from 'react';
import { useSession } from 'next-auth/react';
import { API_BASE_URL } from '@/lib/config';
import { Monitor, AlertTriangle, Plus, X, CheckCircle, Wrench } from 'lucide-react';
import { SoftPageContainer, SoftHeader, SoftButton, SoftCard } from '@/components/ui/SoftUI';
import { SOFT_COLORS } from '@/lib/softui-theme';

const STATUS_CONFIG = {
    idle:        { label: '空闲中', color: 'bg-green-100 text-green-700', dot: 'bg-green-500' },
    in_use:      { label: '使用中', color: 'bg-blue-100 text-blue-700', dot: 'bg-blue-500' },
    fault:       { label: '故障', color: 'bg-red-100 text-red-700', dot: 'bg-red-500' },
    maintenance: { label: '维护中', color: 'bg-amber-100 text-amber-700', dot: 'bg-amber-500' },
};

const TYPE_LABELS: Record<string, string> = {
    vr_headset: 'VR头显', projector: '投影仪', tablet: '平板', speaker: '音响', other: '其他',
};

interface Equipment {
    id: string;
    name: string;
    equipment_type: string;
    serial_number: string | null;
    model_number: string | null;
    status: string;
    fault_count: number;
    purchased_at: string | null;
    notes: string | null;
}

interface FaultReport {
    id: string;
    equipment_id: string;
    equipment_name: string | null;
    description: string;
    severity: string;
    resolved_at: string | null;
    created_at: string;
    reporter_name: string | null;
}

export default function BaseEquipmentPage() {
    const { data: session } = useSession();
    const token = (session?.user as any)?.rawToken;
    const API = API_BASE_URL;

    const [equipment, setEquipment] = useState<Equipment[]>([]);
    const [faults, setFaults] = useState<FaultReport[]>([]);
    const [tab, setTab] = useState<'equipment' | 'faults'>('equipment');
    const [isAddOpen, setIsAddOpen] = useState(false);
    const [isFaultOpen, setIsFaultOpen] = useState(false);
    const [selectedEqId, setSelectedEqId] = useState('');

    const fetchAll = async () => {
        if (!token) return;
        const [eqRes, faultRes] = await Promise.all([
            fetch(`${API}/base/equipment`, { headers: { Authorization: `Bearer ${token}` } }),
            fetch(`${API}/base/equipment/fault-reports`, { headers: { Authorization: `Bearer ${token}` } }),
        ]);
        if (eqRes.ok) setEquipment(await eqRes.json());
        if (faultRes.ok) setFaults(await faultRes.json());
    };

    useEffect(() => { fetchAll(); }, [token]);

    const openFaultReport = (eqId: string) => { setSelectedEqId(eqId); setIsFaultOpen(true); };

    const resolveReport = async (reportId: string) => {
        await fetch(`${API}/base/equipment/fault-reports/${reportId}/resolve`, {
            method: 'PUT',
            headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${token}` },
            body: JSON.stringify({ resolution_notes: '已处理' }),
        });
        fetchAll();
    };

    const faultCount = faults.filter(f => !f.resolved_at).length;

    return (
        <SoftPageContainer>
            <SoftHeader
                title="设备管理"
                subtitle="管理教学硬件，及时上报和处理故障"
                icon={<Monitor size={32} style={{ color: SOFT_COLORS.softBlue }} />}
                variant="blue"
                action={
                    <div className="flex gap-3">
                        <SoftButton variant="outline" onClick={() => setTab('faults')} icon={<AlertTriangle size={16} />}>
                            故障 {faultCount > 0 && <span className="ml-1 bg-red-500 text-white text-xs rounded-full px-1.5">{faultCount}</span>}
                        </SoftButton>
                        <SoftButton variant="blue" onClick={() => setIsAddOpen(true)} icon={<Plus size={20} />}>
                            登记设备
                        </SoftButton>
                    </div>
                }
            />

            {/* Tabs */}
            <div className="flex gap-3 mb-6">
                {[['equipment', '设备列表'], ['faults', '故障报告']].map(([key, label]) => (
                    <button key={key} onClick={() => setTab(key as any)}
                        className={`px-5 py-2 rounded-full text-sm font-medium transition-all ${
                            tab === key ? 'bg-blue-600 text-white shadow-md' : 'bg-white text-gray-600 border border-gray-200'
                        }`}>
                        {label}
                        {key === 'faults' && faultCount > 0 && (
                            <span className="ml-2 bg-red-500 text-white text-xs rounded-full px-1.5 py-0.5">{faultCount}</span>
                        )}
                    </button>
                ))}
            </div>

            {tab === 'equipment' && (
                <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5">
                    {equipment.map(eq => {
                        const statusInfo = STATUS_CONFIG[eq.status as keyof typeof STATUS_CONFIG] || STATUS_CONFIG.idle;
                        return (
                            <SoftCard key={eq.id} variant="white" padding="md" hover>
                                <div className="flex items-start justify-between mb-3">
                                    <div className="w-10 h-10 bg-blue-50 rounded-xl flex items-center justify-center text-blue-600">
                                        <Monitor size={20} />
                                    </div>
                                    <span className={`flex items-center gap-1 px-2 py-1 rounded-full text-xs font-bold ${statusInfo.color}`}>
                                        <span className={`w-1.5 h-1.5 rounded-full ${statusInfo.dot}`}></span>
                                        {statusInfo.label}
                                    </span>
                                </div>
                                <h4 className="font-bold text-gray-900 mb-1">{eq.name}</h4>
                                <p className="text-sm text-gray-400">{TYPE_LABELS[eq.equipment_type] || eq.equipment_type}</p>
                                {eq.serial_number && (
                                    <p className="text-xs font-mono text-gray-400 mt-1">SN: {eq.serial_number}</p>
                                )}
                                <div className="mt-4 pt-3 border-t border-gray-50 flex justify-between items-center">
                                    {eq.fault_count > 0 ? (
                                        <span className="text-xs text-red-600 font-medium">{eq.fault_count} 个未解决故障</span>
                                    ) : (
                                        <span className="text-xs text-green-600 flex items-center gap-1">
                                            <CheckCircle size={12} /> 运行正常
                                        </span>
                                    )}
                                    <button
                                        onClick={() => openFaultReport(eq.id)}
                                        className="text-xs text-orange-600 bg-orange-50 hover:bg-orange-100 px-3 py-1 rounded-full font-medium transition-colors"
                                    >
                                        上报故障
                                    </button>
                                </div>
                            </SoftCard>
                        );
                    })}
                    {equipment.length === 0 && (
                        <div className="col-span-3 text-center py-16 text-gray-400">
                            <Monitor size={40} className="mx-auto mb-3 opacity-30" />
                            <p>暂无设备，点击"登记设备"开始</p>
                        </div>
                    )}
                </div>
            )}

            {tab === 'faults' && (
                <div className="bg-white rounded-2xl shadow-sm border border-gray-100 overflow-hidden">
                    <table className="w-full text-sm">
                        <thead className="bg-gray-50 border-b border-gray-100">
                            <tr>
                                {['设备', '故障描述', '严重程度', '上报人', '上报时间', '状态', '操作'].map(h => (
                                    <th key={h} className="px-4 py-3 text-left text-xs font-bold text-gray-500">{h}</th>
                                ))}
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-gray-50">
                            {faults.map(f => (
                                <tr key={f.id} className={`hover:bg-gray-50 ${f.resolved_at ? 'opacity-50' : ''}`}>
                                    <td className="px-4 py-3 font-medium">{f.equipment_name || '—'}</td>
                                    <td className="px-4 py-3 text-gray-600 max-w-[200px] truncate">{f.description}</td>
                                    <td className="px-4 py-3">
                                        <span className={`text-xs px-2 py-0.5 rounded-full font-medium ${
                                            f.severity === 'critical' ? 'bg-red-100 text-red-700' :
                                            f.severity === 'high' ? 'bg-orange-100 text-orange-700' :
                                            'bg-gray-100 text-gray-600'
                                        }`}>
                                            {f.severity === 'critical' ? '紧急' : f.severity === 'high' ? '严重' : f.severity === 'medium' ? '一般' : '轻微'}
                                        </span>
                                    </td>
                                    <td className="px-4 py-3 text-gray-500">{f.reporter_name || '匿名'}</td>
                                    <td className="px-4 py-3 text-gray-400 text-xs">{new Date(f.created_at).toLocaleDateString('zh-CN')}</td>
                                    <td className="px-4 py-3">
                                        {f.resolved_at ? (
                                            <span className="text-green-600 text-xs flex items-center gap-1"><CheckCircle size={12} /> 已解决</span>
                                        ) : (
                                            <span className="text-red-600 text-xs font-medium">待处理</span>
                                        )}
                                    </td>
                                    <td className="px-4 py-3">
                                        {!f.resolved_at && (
                                            <button onClick={() => resolveReport(f.id)}
                                                className="text-xs bg-green-50 text-green-700 hover:bg-green-100 px-3 py-1 rounded-full font-medium transition-colors">
                                                标为已解决
                                            </button>
                                        )}
                                    </td>
                                </tr>
                            ))}
                            {faults.length === 0 && (
                                <tr><td colSpan={7} className="text-center py-12 text-gray-400">暂无故障记录</td></tr>
                            )}
                        </tbody>
                    </table>
                </div>
            )}

            {isAddOpen && (
                <AddEquipmentModal token={token} onClose={() => setIsAddOpen(false)} onSuccess={() => { setIsAddOpen(false); fetchAll(); }} />
            )}
            {isFaultOpen && (
                <FaultReportModal token={token} equipmentId={selectedEqId} equipment={equipment} onClose={() => setIsFaultOpen(false)} onSuccess={() => { setIsFaultOpen(false); fetchAll(); }} />
            )}
        </SoftPageContainer>
    );
}

function AddEquipmentModal({ token, onClose, onSuccess }: any) {
    const [name, setName] = useState('');
    const [type, setType] = useState('vr_headset');
    const [serial, setSerial] = useState('');
    const [model, setModel] = useState('');
    const API = API_BASE_URL;

    const handleSubmit = async (e: FormEvent) => {
        e.preventDefault();
        const res = await fetch(`${API}/base/equipment`, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${token}` },
            body: JSON.stringify({ name, equipment_type: type, serial_number: serial || null, model_number: model || null }),
        });
        if (res.ok) { onSuccess(); } else { alert('登记失败'); }
    };

    return (
        <div className="fixed inset-0 bg-black/50 flex items-center justify-center z-50 p-4 backdrop-blur-sm">
            <div className="bg-white p-8 rounded-2xl w-full max-w-md shadow-2xl">
                <div className="flex justify-between items-center mb-6">
                    <h3 className="text-xl font-bold">登记设备</h3>
                    <button onClick={onClose}><X size={20} className="text-gray-400" /></button>
                </div>
                <form onSubmit={handleSubmit} className="space-y-4">
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">设备名称</label>
                        <input required value={name} onChange={e => setName(e.target.value)}
                            className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-blue-400" placeholder="例如：VR头显 #001" />
                    </div>
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">设备类型</label>
                        <select value={type} onChange={e => setType(e.target.value)}
                            className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-blue-400">
                            {Object.entries(TYPE_LABELS).map(([k, v]) => <option key={k} value={k}>{v}</option>)}
                        </select>
                    </div>
                    <div className="grid grid-cols-2 gap-3">
                        <div>
                            <label className="text-xs font-bold text-gray-500 uppercase block mb-1">序列号</label>
                            <input value={serial} onChange={e => setSerial(e.target.value)}
                                className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-blue-400" placeholder="可选" />
                        </div>
                        <div>
                            <label className="text-xs font-bold text-gray-500 uppercase block mb-1">型号</label>
                            <input value={model} onChange={e => setModel(e.target.value)}
                                className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-blue-400" placeholder="可选" />
                        </div>
                    </div>
                    <button type="submit" className="w-full bg-blue-600 text-white py-3 rounded-xl font-bold hover:bg-blue-700 mt-2 transition-all">
                        确认登记
                    </button>
                </form>
            </div>
        </div>
    );
}

function FaultReportModal({ token, equipmentId, equipment, onClose, onSuccess }: any) {
    const [eqId, setEqId] = useState(equipmentId || '');
    const [description, setDescription] = useState('');
    const [severity, setSeverity] = useState('medium');
    const API = API_BASE_URL;

    const handleSubmit = async (e: FormEvent) => {
        e.preventDefault();
        const res = await fetch(`${API}/base/equipment/fault-reports`, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${token}` },
            body: JSON.stringify({ equipment_id: eqId, description, severity }),
        });
        if (res.ok) { onSuccess(); } else { alert('上报失败'); }
    };

    return (
        <div className="fixed inset-0 bg-black/50 flex items-center justify-center z-50 p-4 backdrop-blur-sm">
            <div className="bg-white p-8 rounded-2xl w-full max-w-md shadow-2xl">
                <div className="flex justify-between items-center mb-6">
                    <h3 className="text-xl font-bold text-red-700 flex items-center gap-2"><AlertTriangle size={20} /> 上报故障</h3>
                    <button onClick={onClose}><X size={20} className="text-gray-400" /></button>
                </div>
                <form onSubmit={handleSubmit} className="space-y-4">
                    {!equipmentId && (
                        <div>
                            <label className="text-xs font-bold text-gray-500 uppercase block mb-1">选择设备</label>
                            <select required value={eqId} onChange={e => setEqId(e.target.value)}
                                className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-red-400">
                                <option value="">请选择...</option>
                                {equipment.map((eq: Equipment) => <option key={eq.id} value={eq.id}>{eq.name}</option>)}
                            </select>
                        </div>
                    )}
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">故障描述</label>
                        <textarea required value={description} onChange={e => setDescription(e.target.value)}
                            rows={3} className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-red-400 resize-none"
                            placeholder="详细描述故障情况..." />
                    </div>
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-2">严重程度</label>
                        <div className="grid grid-cols-4 gap-2">
                            {[['low', '轻微', 'bg-gray-100 text-gray-600'], ['medium', '一般', 'bg-yellow-100 text-yellow-700'],
                              ['high', '严重', 'bg-orange-100 text-orange-700'], ['critical', '紧急', 'bg-red-100 text-red-700']].map(([k, l, c]) => (
                                <button type="button" key={k} onClick={() => setSeverity(k)}
                                    className={`py-2 rounded-xl text-xs font-bold border-2 transition-all ${severity === k ? 'border-red-400 ' + c : 'border-transparent ' + c}`}>
                                    {l}
                                </button>
                            ))}
                        </div>
                    </div>
                    <button type="submit" className="w-full bg-red-600 text-white py-3 rounded-xl font-bold hover:bg-red-700 mt-2 transition-all">
                        提交故障报告
                    </button>
                </form>
            </div>
        </div>
    );
}
