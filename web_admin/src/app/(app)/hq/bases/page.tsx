/*
 * 总部管理: 基地管理 (V19.0 - Soft UI Evolution)
 */
'use client';

import { useState, useEffect, FormEvent } from 'react';
import { useSession } from 'next-auth/react';
import { API_BASE_URL } from '@/lib/config';
import {
    Building2, MapPin, Plus, UserPlus, X, ShieldCheck,
    RefreshCw, Copy, Check, Pencil, Star, Calendar
} from 'lucide-react';

// Soft UI Components
import { SoftPageContainer, SoftHeader, SoftButton, SoftCard, SoftInput } from '@/components/ui/SoftUI';
import { SOFT_COLORS } from '@/lib/softui-theme';

const LICENSE_TIERS = {
    STANDARD: { label: '标准版', color: 'bg-gray-100 text-gray-600', dot: 'bg-gray-400' },
    PREMIUM:  { label: '高级版', color: 'bg-purple-100 text-purple-700', dot: 'bg-purple-500' },
    ENTERPRISE: { label: '旗舰版', color: 'bg-amber-100 text-amber-700', dot: 'bg-amber-500' },
} as const;

interface Base {
    id: string;
    name: string;
    address: string | null;
    code?: string;
    license_tier?: string;
    auth_start_date?: string | null;
    auth_end_date?: string | null;
}

export default function TenantBasesPage() {
    const { data: session } = useSession();
    const token = (session?.user as any)?.rawToken;
    const API = API_BASE_URL;

    const [bases, setBases] = useState<Base[]>([]);

    // 弹窗状态管理
    const [isModalOpen, setIsModalOpen] = useState(false);
    const [editingBase, setEditingBase] = useState<Base | null>(null); // 如果有值则是编辑模式，null为创建模式

    const [isAssignOpen, setIsAssignOpen] = useState(false);
    const [targetBase, setTargetBase] = useState<Base | null>(null);

    const [isLicenseOpen, setIsLicenseOpen] = useState(false);

    const fetchBases = async () => {
        if (!token) return;
        try {
            const res = await fetch(`${API}/bases`, { headers: { 'Authorization': `Bearer ${token}` } });
            if (res.ok) setBases(await res.json());
        } catch (e) { console.error(e); }
    };

    useEffect(() => { fetchBases(); }, [token]);

    // 打开创建弹窗
    const handleCreate = () => {
        setEditingBase(null);
        setIsModalOpen(true);
    };

    // 打开编辑弹窗
    const handleEdit = (base: Base) => {
        setEditingBase(base);
        setIsModalOpen(true);
    };

    return (
        <SoftPageContainer>
            <SoftHeader
                title="基地管理"
                subtitle="管理所有分校/基地，设置代号以生成订单。"
                icon={<Building2 size={32} style={{ color: SOFT_COLORS.softGreen }} />}
                variant="green"
                action={
                    <SoftButton variant="green" onClick={handleCreate} icon={<Plus size={20} />}>
                        新建基地
                    </SoftButton>
                }
            />

            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
                {bases.map(base => (
                    <SoftCard key={base.id} variant="white" padding="md" hover className="group relative overflow-hidden">

                        {/* 顶部操作区 */}
                        <div className="flex justify-between items-start mb-4">
                            <div className="w-12 h-12 bg-indigo-50 rounded-xl flex items-center justify-center text-indigo-600 font-bold text-lg">
                                {base.code || <Building2 size={24} />}
                            </div>
                            <div className="flex gap-2">
                                <button
                                    onClick={() => handleEdit(base)}
                                    className="w-8 h-8 flex items-center justify-center rounded-full bg-gray-100 text-gray-500 hover:bg-gray-200 hover:text-black transition-colors"
                                    title="编辑信息"
                                >
                                    <Pencil size={14} />
                                </button>
                                <button
                                    onClick={() => { setTargetBase(base); setIsLicenseOpen(true); }}
                                    className="text-xs bg-purple-50 text-purple-700 px-3 py-1.5 rounded-full font-bold hover:bg-purple-100 flex items-center gap-1 transition-colors"
                                    title="管理授权"
                                >
                                    <Star size={14} /> 授权
                                </button>
                                <button
                                    onClick={() => { setTargetBase(base); setIsAssignOpen(true); }}
                                    className="text-xs bg-indigo-50 text-indigo-700 px-3 py-1.5 rounded-full font-bold hover:bg-indigo-100 flex items-center gap-1 transition-colors"
                                >
                                    <UserPlus size={14} /> 任命校长
                                </button>
                            </div>
                        </div>

                        <h3 className="text-xl font-bold text-gray-900 mb-2">{base.name}</h3>
                        <div className="flex items-center gap-2 text-sm text-gray-500 min-h-[20px]">
                            <MapPin size={16} />
                            {base.address || "地址未录入"}
                        </div>

                        <div className="mt-6 pt-4 border-t border-gray-50 flex justify-between items-center text-xs text-gray-400">
                            <span className="font-mono bg-gray-100 px-1.5 py-0.5 rounded text-gray-500">
                                CODE: <span className="text-indigo-600 font-bold">{base.code || '---'}</span>
                            </span>
                            {(() => {
                                const tier = base.license_tier || 'STANDARD';
                                const t = LICENSE_TIERS[tier as keyof typeof LICENSE_TIERS] || LICENSE_TIERS.STANDARD;
                                return (
                                    <span className={`flex items-center gap-1 px-2 py-0.5 rounded-full text-xs font-bold ${t.color}`}>
                                        <span className={`w-1.5 h-1.5 rounded-full ${t.dot}`}></span>
                                        {t.label}
                                    </span>
                                );
                            })()}
                        </div>
                    </SoftCard>
                ))}
            </div>

            {/* 统一的 基地信息弹窗 (创建/编辑) */}
            {isModalOpen && (
                <BaseInfoModal
                    token={token}
                    initialData={editingBase} // 传入初始数据
                    onClose={() => setIsModalOpen(false)}
                    onSuccess={fetchBases}
                />
            )}

            {/* 任命校长弹窗 */}
            {isAssignOpen && targetBase && (
                <AssignPrincipalModal
                    token={token}
                    base={targetBase}
                    onClose={() => setIsAssignOpen(false)}
                />
            )}

            {/* 授权管理弹窗 */}
            {isLicenseOpen && targetBase && (
                <LicenseTierModal
                    token={token}
                    base={targetBase}
                    onClose={() => { setIsLicenseOpen(false); fetchBases(); }}
                />
            )}
        </SoftPageContainer>
    );
}

// --- 组件: 基地信息弹窗 (合并了创建和编辑) ---
function BaseInfoModal({ token, initialData, onClose, onSuccess }: any) {
    const isEdit = !!initialData;
    const [name, setName] = useState(initialData?.name || "");
    const [addr, setAddr] = useState(initialData?.address || "");
    const [code, setCode] = useState(initialData?.code || "");
    const API = API_BASE_URL;

    const handleSubmit = async (e: FormEvent) => {
        e.preventDefault();

        const url = isEdit ? `${API}/bases/${initialData.id}` : `${API}/bases`;
        const method = isEdit ? 'PUT' : 'POST';

        const payload = {
            name,
            address: addr,
            code: code.toUpperCase()
        };

        console.log('[bases] submit start', { url, method, payload, token: token ? `${String(token).slice(0, 20)}...` : 'MISSING' });

        try {
            const res = await fetch(url, {
                method,
                headers: { 'Content-Type': 'application/json', 'Authorization': `Bearer ${token}` },
                body: JSON.stringify(payload)
            });

            console.log('[bases] response', res.status, res.ok);

            if (res.ok) {
                alert(isEdit ? "更新成功！" : "创建成功！");
                onSuccess();
                onClose();
            } else if (res.status === 409) {
                const body = await res.text();
                console.error('[bases] 409 conflict', body);
                alert("失败：该基地代号已存在，请更换！");
            } else {
                const body = await res.text();
                console.error('[bases] error', res.status, body);
                alert(`操作失败 (${res.status}): ${body}`);
            }
        } catch (error) {
            console.error('[bases] network error', error);
            alert(`网络错误: ${error}`);
        }
    };

    return (
        <div className="fixed inset-0 bg-black/50 flex items-center justify-center z-50 p-4 backdrop-blur-sm animate-in fade-in">
            <div className="bg-white p-8 rounded-2xl w-full max-w-md shadow-2xl">
                <div className="flex justify-between items-center mb-6">
                    <h3 className="text-xl font-bold">{isEdit ? "编辑基地信息" : "新建分校/基地"}</h3>
                    <button onClick={onClose}><X className="text-gray-400 hover:text-gray-600" /></button>
                </div>
                <form onSubmit={handleSubmit} className="space-y-4">
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">基地名称</label>
                        <input required value={name} onChange={e => setName(e.target.value)} className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-indigo-500" placeholder="例如: 深圳南山旗舰店" />
                    </div>

                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">
                            基地代号 <span className="text-red-500">*</span>
                        </label>
                        <div className="flex gap-3 items-center">
                            <input
                                required
                                maxLength={4}
                                value={code}
                                onChange={e => setCode(e.target.value.replace(/[^a-zA-Z0-9]/g, '').toUpperCase())}
                                className="w-24 p-3 border rounded-xl outline-none focus:ring-2 focus:ring-indigo-500 font-mono text-lg font-bold tracking-wider uppercase text-center"
                                placeholder="SZ1"
                            />
                            <div className="flex-1 text-xs text-gray-400 bg-gray-50 p-2 rounded-lg leading-relaxed">
                                订单前缀：<span className="text-indigo-600 font-bold font-mono">RET-{code || 'XXX'}-...</span>
                            </div>
                        </div>
                    </div>

                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">详细地址</label>
                        <input value={addr} onChange={e => setAddr(e.target.value)} className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-indigo-500" />
                    </div>

                    <button type="submit" className="w-full bg-indigo-600 text-white py-3 rounded-xl font-bold hover:bg-indigo-700 mt-4 shadow-lg shadow-indigo-200 transition-transform active:scale-95">
                        {isEdit ? "保存修改" : "确认创建"}
                    </button>
                </form>
            </div>
        </div>
    );
}

// --- 组件: License 授权管理弹窗 ---
function LicenseTierModal({ token, base, onClose }: any) {
    const [tier, setTier] = useState<string>(base.license_tier || 'STANDARD');
    const [authStart, setAuthStart] = useState(base.auth_start_date?.slice(0, 10) || '');
    const [authEnd, setAuthEnd] = useState(base.auth_end_date?.slice(0, 10) || '');
    const [saving, setSaving] = useState(false);
    const API = API_BASE_URL;

    const handleSave = async () => {
        setSaving(true);
        try {
            const res = await fetch(`${API}/hq/bases/${base.id}/license`, {
                method: 'PUT',
                headers: { 'Content-Type': 'application/json', 'Authorization': `Bearer ${token}` },
                body: JSON.stringify({
                    license_tier: tier,
                    auth_start_date: authStart || null,
                    auth_end_date: authEnd || null,
                })
            });
            if (res.ok) { onClose(); } else { alert('保存失败'); }
        } catch { alert('网络错误'); }
        finally { setSaving(false); }
    };

    return (
        <div className="fixed inset-0 bg-black/50 flex items-center justify-center z-50 p-4 backdrop-blur-sm">
            <div className="bg-white rounded-2xl w-full max-w-md shadow-2xl overflow-hidden">
                <div className="bg-gradient-to-r from-purple-600 to-indigo-600 p-6 text-white">
                    <div className="flex justify-between items-center">
                        <div>
                            <h3 className="text-xl font-bold">授权管理</h3>
                            <p className="text-purple-200 text-sm mt-1">{base.name}</p>
                        </div>
                        <button onClick={onClose} className="text-white/70 hover:text-white"><X size={20} /></button>
                    </div>
                </div>

                <div className="p-6 space-y-5">
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-3">授权层级</label>
                        <div className="grid grid-cols-3 gap-3">
                            {Object.entries(LICENSE_TIERS).map(([key, t]) => (
                                <button
                                    key={key}
                                    onClick={() => setTier(key)}
                                    className={`p-3 rounded-xl border-2 text-center transition-all ${
                                        tier === key
                                            ? 'border-purple-500 bg-purple-50'
                                            : 'border-gray-200 hover:border-gray-300'
                                    }`}
                                >
                                    <div className={`w-3 h-3 rounded-full mx-auto mb-1 ${t.dot}`}></div>
                                    <div className="text-xs font-bold text-gray-700">{t.label}</div>
                                </button>
                            ))}
                        </div>
                    </div>

                    <div className="grid grid-cols-2 gap-4">
                        <div>
                            <label className="text-xs font-bold text-gray-500 uppercase block mb-1">
                                <Calendar size={12} className="inline mr-1" />授权开始日
                            </label>
                            <input type="date" value={authStart} onChange={e => setAuthStart(e.target.value)}
                                className="w-full p-2.5 border rounded-xl text-sm outline-none focus:ring-2 focus:ring-purple-400" />
                        </div>
                        <div>
                            <label className="text-xs font-bold text-gray-500 uppercase block mb-1">
                                <Calendar size={12} className="inline mr-1" />授权到期日
                            </label>
                            <input type="date" value={authEnd} onChange={e => setAuthEnd(e.target.value)}
                                className="w-full p-2.5 border rounded-xl text-sm outline-none focus:ring-2 focus:ring-purple-400" />
                        </div>
                    </div>

                    <div className={`text-xs rounded-lg p-3 ${
                        tier === 'ENTERPRISE' ? 'bg-amber-50 text-amber-700' :
                        tier === 'PREMIUM' ? 'bg-purple-50 text-purple-700' :
                        'bg-gray-50 text-gray-500'
                    }`}>
                        {tier === 'STANDARD' && '标准版：可访问基础课程包和活动 SOP'}
                        {tier === 'PREMIUM' && '高级版：标准版全部内容 + 高级 VR 素材包'}
                        {tier === 'ENTERPRISE' && '旗舰版：无限制访问所有内容，含专属定制服务'}
                    </div>

                    <button
                        onClick={handleSave}
                        disabled={saving}
                        className="w-full bg-purple-600 text-white py-3 rounded-xl font-bold hover:bg-purple-700 disabled:opacity-50 transition-all"
                    >
                        {saving ? '保存中...' : '确认保存'}
                    </button>
                </div>
            </div>
        </div>
    );
}

// --- 组件: 任命校长 (保持不变) ---
function AssignPrincipalModal({ token, base, onClose }: any) {
    const [email, setEmail] = useState("");
    const [name, setName] = useState("");

    const generatePassword = () => {
        const chars = "abcdefghijkmnpqrstuvwxyz23456789ABCDEFGHJKLMNPQRSTUVWXYZ!@#$";
        let pass = "";
        for (let i = 0; i < 8; i++) pass += chars.charAt(Math.floor(Math.random() * chars.length));
        return pass;
    };

    const [password, setPassword] = useState(generatePassword());
    const [copied, setCopied] = useState(false);
    const API = API_BASE_URL;

    const handleRegenerate = () => { setPassword(generatePassword()); setCopied(false); };
    const handleCopy = () => {
        const textArea = document.createElement("textarea");
        textArea.value = password;
        textArea.style.position = "fixed"; textArea.style.left = "-9999px";
        document.body.appendChild(textArea); textArea.select();
        try { document.execCommand('copy'); setCopied(true); } catch (e) { console.error(e); }
        document.body.removeChild(textArea);
        setTimeout(() => setCopied(false), 2000);
    };

    const handleSubmit = async (e: FormEvent) => {
        e.preventDefault();
        try {
            const res = await fetch(`${API}/hq/users`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', 'Authorization': `Bearer ${token}` },
                body: JSON.stringify({
                    email, full_name: name, password: password, role_key: 'role.base.admin', base_id: base.id,
                    phone_number: null, gender: null, blood_type: null, date_of_birth: null, address: null
                })
            });

            if (res.ok) {
                alert(`✅ 任命成功！\n请务必将密码发送给校长：\n\n账号: ${email}\n密码: ${password}`);
                onClose();
            } else { alert("操作失败：邮箱可能已存在"); }
        } catch (e) { alert("网络错误"); }
    };

    return (
        <div className="fixed inset-0 bg-black/50 flex items-center justify-center z-50 p-4 backdrop-blur-sm animate-in fade-in">
            <div className="bg-white p-8 rounded-2xl w-full max-w-md shadow-2xl border-t-4 border-indigo-600">
                <div className="flex justify-between items-center mb-2">
                    <h3 className="text-xl font-bold text-gray-900">任命校长</h3>
                    <button onClick={onClose}><X className="text-gray-400 hover:text-gray-600" /></button>
                </div>
                <p className="text-sm text-gray-500 mb-6">
                    正在为 <span className="font-bold text-indigo-600">{base.name}</span> 创建管理员账号。
                </p>
                <form onSubmit={handleSubmit} className="space-y-4">
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">登录邮箱 (账号)</label>
                        <input type="email" required value={email} onChange={e => setEmail(e.target.value)} className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-indigo-500" placeholder="例如: principal@sz.com" />
                    </div>
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">校长姓名</label>
                        <input required value={name} onChange={e => setName(e.target.value)} className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-indigo-500" placeholder="例如: 王校长" />
                    </div>
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">初始密码 (自动生成)</label>
                        <div className="flex gap-2">
                            <div className="relative flex-1">
                                <input readOnly value={password} className="w-full p-3 border rounded-xl bg-gray-50 font-mono text-gray-800 tracking-wider outline-none" />
                                <button type="button" onClick={handleRegenerate} className="absolute right-3 top-3 text-gray-400 hover:text-indigo-600 transition-colors" title="重新生成"><RefreshCw size={18} /></button>
                            </div>
                            <button type="button" onClick={handleCopy} className={`px-4 rounded-xl border flex items-center gap-1 transition-all ${copied ? 'bg-green-50 border-green-200 text-green-700' : 'bg-white border-gray-200 hover:border-indigo-300 text-gray-600'}`}>
                                {copied ? <Check size={18} /> : <Copy size={18} />}<span className="text-sm font-bold">{copied ? "已复制" : "复制"}</span>
                            </button>
                        </div>
                    </div>
                    <div className="pt-2">
                        <button type="submit" className="w-full bg-black text-white py-3 rounded-xl font-bold hover:bg-gray-800 flex items-center justify-center gap-2 transition-transform active:scale-95"><ShieldCheck size={18} /> 确认创建账号</button>
                    </div>
                </form>
            </div>
        </div>
    );
}