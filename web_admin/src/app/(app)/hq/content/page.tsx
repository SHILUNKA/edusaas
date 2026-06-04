/*
 * 总部管理: 内容中心 (Track B)
 * 管理课程包、VR素材、活动SOP，设置访问层级
 */
'use client';

import { useState, useEffect, FormEvent } from 'react';
import { useSession } from 'next-auth/react';
import { API_BASE_URL } from '@/lib/config';
import { BookOpen, Film, ClipboardList, Plus, X, Upload } from 'lucide-react';
import { SoftPageContainer, SoftHeader, SoftButton, SoftCard } from '@/components/ui/SoftUI';
import { SOFT_COLORS } from '@/lib/softui-theme';

const PACKAGE_TYPES = {
    course: { label: '课程包', icon: BookOpen, color: 'text-blue-600 bg-blue-50' },
    vr_material: { label: 'VR素材', icon: Film, color: 'text-purple-600 bg-purple-50' },
    activity_sop: { label: '活动SOP', icon: ClipboardList, color: 'text-green-600 bg-green-50' },
};

const TIER_STYLES = {
    STANDARD: 'bg-gray-100 text-gray-600',
    PREMIUM: 'bg-purple-100 text-purple-700',
    ENTERPRISE: 'bg-amber-100 text-amber-700',
};

const TIER_LABELS = { STANDARD: '标准版', PREMIUM: '高级版', ENTERPRISE: '旗舰版' };

interface ContentPackage {
    id: string;
    name: string;
    description: string | null;
    package_type: string;
    tier_required: string;
    file_url: string | null;
    cover_url: string | null;
    is_active: boolean;
    created_at: string;
}

export default function ContentCenterPage() {
    const { data: session } = useSession();
    const token = (session?.user as any)?.rawToken;
    const API = API_BASE_URL;

    const [packages, setPackages] = useState<ContentPackage[]>([]);
    const [filter, setFilter] = useState('all');
    const [isModalOpen, setIsModalOpen] = useState(false);

    const fetchPackages = async () => {
        if (!token) return;
        try {
            const res = await fetch(`${API}/hq/content-packages`, {
                headers: { 'Authorization': `Bearer ${token}` }
            });
            if (res.ok) setPackages(await res.json());
        } catch (e) { console.error(e); }
    };

    useEffect(() => { fetchPackages(); }, [token]);

    const filtered = filter === 'all' ? packages : packages.filter(p => p.package_type === filter);

    const stats = {
        total: packages.length,
        standard: packages.filter(p => p.tier_required === 'STANDARD').length,
        premium: packages.filter(p => p.tier_required === 'PREMIUM').length,
        enterprise: packages.filter(p => p.tier_required === 'ENTERPRISE').length,
    };

    return (
        <SoftPageContainer>
            <SoftHeader
                title="内容中心"
                subtitle="管理课程包、VR素材和活动SOP，按授权层级分发给各基地"
                icon={<BookOpen size={32} style={{ color: SOFT_COLORS.softPurple }} />}
                variant="purple"
                action={
                    <SoftButton variant="purple" onClick={() => setIsModalOpen(true)} icon={<Plus size={20} />}>
                        上传内容包
                    </SoftButton>
                }
            />

            {/* Stats Row */}
            <div className="grid grid-cols-4 gap-4 mb-6">
                {[
                    { label: '全部内容', value: stats.total, color: 'text-gray-700' },
                    { label: '标准版可用', value: stats.standard, color: 'text-gray-600' },
                    { label: '高级版专属', value: stats.premium, color: 'text-purple-600' },
                    { label: '旗舰版专属', value: stats.enterprise, color: 'text-amber-600' },
                ].map(s => (
                    <SoftCard key={s.label} variant="white" padding="sm">
                        <div className={`text-2xl font-bold ${s.color}`}>{s.value}</div>
                        <div className="text-xs text-gray-400 mt-1">{s.label}</div>
                    </SoftCard>
                ))}
            </div>

            {/* Filter Tabs */}
            <div className="flex gap-2 mb-6 flex-wrap">
                {[['all', '全部'], ...Object.entries(PACKAGE_TYPES).map(([k, v]) => [k, v.label])].map(([key, label]) => (
                    <button
                        key={key}
                        onClick={() => setFilter(key)}
                        className={`px-4 py-2 rounded-full text-sm font-medium transition-all ${
                            filter === key
                                ? 'bg-purple-600 text-white shadow-md shadow-purple-200'
                                : 'bg-white text-gray-600 border border-gray-200 hover:border-purple-300'
                        }`}
                    >
                        {label}
                    </button>
                ))}
            </div>

            {/* Content Grid */}
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5">
                {filtered.map(pkg => {
                    const typeInfo = PACKAGE_TYPES[pkg.package_type as keyof typeof PACKAGE_TYPES] || PACKAGE_TYPES.course;
                    const Icon = typeInfo.icon;
                    return (
                        <SoftCard key={pkg.id} variant="white" padding="md" hover>
                            <div className="flex items-start justify-between mb-3">
                                <div className={`w-10 h-10 rounded-xl flex items-center justify-center ${typeInfo.color}`}>
                                    <Icon size={20} />
                                </div>
                                <span className={`text-xs font-bold px-2 py-1 rounded-full ${TIER_STYLES[pkg.tier_required as keyof typeof TIER_STYLES] || TIER_STYLES.STANDARD}`}>
                                    {TIER_LABELS[pkg.tier_required as keyof typeof TIER_LABELS] || pkg.tier_required}
                                </span>
                            </div>

                            <h4 className="font-bold text-gray-900 mb-1">{pkg.name}</h4>
                            {pkg.description && (
                                <p className="text-sm text-gray-500 line-clamp-2 mb-3">{pkg.description}</p>
                            )}

                            <div className="flex items-center justify-between mt-3 pt-3 border-t border-gray-50">
                                <span className="text-xs text-gray-400">{typeInfo.label}</span>
                                {pkg.file_url && (
                                    <a href={pkg.file_url} target="_blank" rel="noopener noreferrer"
                                        className="text-xs text-purple-600 hover:underline flex items-center gap-1">
                                        <Upload size={12} /> 查看文件
                                    </a>
                                )}
                            </div>
                        </SoftCard>
                    );
                })}

                {filtered.length === 0 && (
                    <div className="col-span-3 text-center py-16 text-gray-400">
                        <BookOpen size={40} className="mx-auto mb-3 opacity-30" />
                        <p>暂无内容包，点击右上角上传</p>
                    </div>
                )}
            </div>

            {isModalOpen && (
                <CreatePackageModal
                    token={token}
                    onClose={() => setIsModalOpen(false)}
                    onSuccess={() => { setIsModalOpen(false); fetchPackages(); }}
                />
            )}
        </SoftPageContainer>
    );
}

function CreatePackageModal({ token, onClose, onSuccess }: any) {
    const [name, setName] = useState('');
    const [description, setDescription] = useState('');
    const [packageType, setPackageType] = useState('course');
    const [tierRequired, setTierRequired] = useState('STANDARD');
    const [fileUrl, setFileUrl] = useState('');
    const API = API_BASE_URL;

    const handleSubmit = async (e: FormEvent) => {
        e.preventDefault();
        try {
            const res = await fetch(`${API}/hq/content-packages`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', 'Authorization': `Bearer ${token}` },
                body: JSON.stringify({ name, description, package_type: packageType, tier_required: tierRequired, file_url: fileUrl || null })
            });
            if (res.ok) { onSuccess(); } else { alert('创建失败'); }
        } catch { alert('网络错误'); }
    };

    return (
        <div className="fixed inset-0 bg-black/50 flex items-center justify-center z-50 p-4 backdrop-blur-sm">
            <div className="bg-white p-8 rounded-2xl w-full max-w-md shadow-2xl">
                <div className="flex justify-between items-center mb-6">
                    <h3 className="text-xl font-bold">上传内容包</h3>
                    <button onClick={onClose}><X className="text-gray-400 hover:text-gray-600" size={20} /></button>
                </div>
                <form onSubmit={handleSubmit} className="space-y-4">
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">内容名称</label>
                        <input required value={name} onChange={e => setName(e.target.value)}
                            className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-purple-400"
                            placeholder="例如：嫦娥探月VR体验包" />
                    </div>
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">内容类型</label>
                        <select value={packageType} onChange={e => setPackageType(e.target.value)}
                            className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-purple-400">
                            {Object.entries(PACKAGE_TYPES).map(([k, v]) => (
                                <option key={k} value={k}>{v.label}</option>
                            ))}
                        </select>
                    </div>
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">访问层级</label>
                        <select value={tierRequired} onChange={e => setTierRequired(e.target.value)}
                            className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-purple-400">
                            <option value="STANDARD">标准版（全部基地可用）</option>
                            <option value="PREMIUM">高级版（需高级授权）</option>
                            <option value="ENTERPRISE">旗舰版（需旗舰授权）</option>
                        </select>
                    </div>
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">简介</label>
                        <textarea value={description} onChange={e => setDescription(e.target.value)}
                            rows={2}
                            className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-purple-400 resize-none"
                            placeholder="内容简介..." />
                    </div>
                    <div>
                        <label className="text-xs font-bold text-gray-500 uppercase block mb-1">文件链接 (可选)</label>
                        <input value={fileUrl} onChange={e => setFileUrl(e.target.value)}
                            className="w-full p-3 border rounded-xl outline-none focus:ring-2 focus:ring-purple-400"
                            placeholder="https://..." />
                    </div>
                    <button type="submit"
                        className="w-full bg-purple-600 text-white py-3 rounded-xl font-bold hover:bg-purple-700 mt-2 transition-all">
                        确认上传
                    </button>
                </form>
            </div>
        </div>
    );
}
