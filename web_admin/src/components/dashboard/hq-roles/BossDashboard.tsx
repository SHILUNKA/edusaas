'use client';
import { TrendingUp, Building2, Wallet, Users, Map } from 'lucide-react';

export default function BossDashboard({ stats }: any) {
    return (
        <div className="space-y-8 animate-in fade-in slide-in-from-bottom-4 duration-500">
            <div className="flex justify-between items-center">
                <div>
                    <h2 className="text-3xl font-bold bg-gradient-to-r from-sky-600 to-indigo-600 bg-clip-text text-transparent">集团运营驾驶舱</h2>
                    <p className="text-slate-500 mt-1 font-medium">上帝视角查看集团全盘数据</p>
                </div>
                <div className="text-sm font-semibold bg-gradient-to-r from-purple-100 to-pink-100 text-purple-700 px-4 py-2 rounded-2xl shadow-sm shadow-purple-200/50 border border-purple-200/50">
                    👑 总经理视图
                </div>
            </div>

            {/* 核心指标 - Soft UI Cards */}
            <div className="grid grid-cols-1 md:grid-cols-4 gap-6">
                <StatCard icon={Building2} label="运营分校" value={stats?.basic?.total_bases || 0} unit="家" color="blue" />
                <StatCard icon={Users} label="集团总学员" value={stats?.basic?.total_students?.toLocaleString() || 0} unit="人" color="indigo" />
                <StatCard icon={Wallet} label="今日总营收" value={`¥${(stats?.basic?.today_revenue / 100).toLocaleString()}`} unit="" color="emerald" />
                <StatCard icon={TrendingUp} label="平均增长率" value={`+${stats?.basic?.revenue_growth_rate || 0}`} unit="%" color="purple" />
            </div>

            {/* 图表与地图 - Soft UI Styling */}
            <div className="grid grid-cols-1 md:grid-cols-3 gap-6">
                {/* 左侧：业绩排名 - Soft Pink Card */}
                <div className="bg-gradient-to-br from-white to-pink-50/30 p-6 rounded-3xl border border-pink-100/50 shadow-lg shadow-pink-200/30 backdrop-blur-sm md:col-span-1">
                    <h3 className="font-bold text-slate-800 mb-5 flex items-center gap-2">
                        <span className="w-1.5 h-1.5 rounded-full bg-gradient-to-r from-pink-400 to-rose-400 shadow-sm"></span>
                        分校业绩排行榜 (Top 5)
                    </h3>
                    <div className="space-y-4">
                        {stats?.basic?.base_rankings?.length > 0 ? (
                            stats.basic.base_rankings.map((base: any, idx: number) => {
                                const maxRevenue = stats.basic.base_rankings[0].total_income || 1;
                                const percent = Math.round(((base.total_income || 0) / maxRevenue) * 100);
                                return (
                                    <RankItem
                                        key={base.base_id}
                                        rank={idx + 1}
                                        name={base.base_name}
                                        amount={`¥${((base.total_income || 0) / 1000000).toFixed(1)}w`}
                                        percent={percent}
                                    />
                                );
                            })
                        ) : (
                            <div className="text-center py-12 text-slate-400 text-sm bg-white/50 rounded-2xl border border-slate-100">
                                暂无业绩数据
                            </div>
                        )}
                    </div>
                </div>

                {/* 右侧：全国分布 - Soft Blue Card */}
                <div className="bg-gradient-to-br from-white to-sky-50/30 p-6 rounded-3xl border border-sky-100/50 shadow-lg shadow-sky-200/30 backdrop-blur-sm md:col-span-2 flex flex-col items-center justify-center">
                    <div className="bg-gradient-to-br from-sky-100 to-indigo-100 w-20 h-20 rounded-2xl flex items-center justify-center mb-4 shadow-md shadow-sky-200/50">
                        <Map size={40} className="text-sky-600" />
                    </div>
                    <span className="text-slate-500 font-medium">中国地图 / 业务分布热力图</span>
                    <span className="text-xs text-slate-400 mt-1">敬请期待</span>
                </div>
            </div>
        </div>
    );
}

// Soft UI StatCard Component
function StatCard({ icon: Icon, label, value, unit, color }: any) {
    const colorConfig: any = {
        blue: {
            gradient: 'from-sky-400 to-blue-500',
            bg: 'from-sky-50 to-blue-50',
            shadow: 'shadow-sky-200/40',
            border: 'border-sky-100/50',
            iconBg: 'from-sky-100 to-blue-100',
            iconColor: 'text-sky-600'
        },
        indigo: {
            gradient: 'from-indigo-400 to-purple-500',
            bg: 'from-indigo-50 to-purple-50',
            shadow: 'shadow-indigo-200/40',
            border: 'border-indigo-100/50',
            iconBg: 'from-indigo-100 to-purple-100',
            iconColor: 'text-indigo-600'
        },
        emerald: {
            gradient: 'from-emerald-400 to-teal-500',
            bg: 'from-emerald-50 to-teal-50',
            shadow: 'shadow-emerald-200/40',
            border: 'border-emerald-100/50',
            iconBg: 'from-emerald-100 to-teal-100',
            iconColor: 'text-emerald-600'
        },
        purple: {
            gradient: 'from-purple-400 to-pink-500',
            bg: 'from-purple-50 to-pink-50',
            shadow: 'shadow-purple-200/40',
            border: 'border-purple-100/50',
            iconBg: 'from-purple-100 to-pink-100',
            iconColor: 'text-purple-600'
        }
    };

    const cfg = colorConfig[color];

    return (
        <div className={`bg-gradient-to-br ${cfg.bg} p-6 rounded-3xl border ${cfg.border} shadow-lg ${cfg.shadow} backdrop-blur-sm flex items-center gap-4 hover:scale-[1.02] transition-all duration-300 group cursor-pointer`}>
            <div className={`w-14 h-14 rounded-2xl bg-gradient-to-br ${cfg.iconBg} flex items-center justify-center shadow-md shadow-slate-300/30 group-hover:scale-110 transition-transform duration-300`}>
                <Icon size={28} className={cfg.iconColor} />
            </div>
            <div>
                <div className="text-sm text-slate-600 font-semibold uppercase tracking-wide mb-1">{label}</div>
                <div className="text-3xl font-bold text-slate-800">
                    {value} <span className="text-sm text-slate-500 font-medium">{unit}</span>
                </div>
            </div>
        </div>
    );
}

// Soft UI RankItem Component
function RankItem({ rank, name, amount, percent }: any) {
    const rankColors = rank === 1
        ? 'bg-gradient-to-r from-yellow-400 to-amber-500 shadow-yellow-300/50'
        : rank === 2
            ? 'bg-gradient-to-r from-slate-300 to-gray-400 shadow-slate-300/50'
            : rank === 3
                ? 'bg-gradient-to-r from-orange-400 to-amber-500 shadow-orange-300/50'
                : 'bg-gradient-to-r from-sky-100 to-indigo-100 text-sky-700';

    return (
        <div className="p-3 rounded-2xl bg-white/50 border border-slate-100 hover:shadow-md transition-all duration-200">
            <div className="flex justify-between text-sm mb-2">
                <span className="font-bold text-slate-700 flex items-center gap-2">
                    <span className={`w-6 h-6 rounded-xl flex items-center justify-center text-xs font-bold text-white shadow-md ${rankColors}`}>
                        {rank}
                    </span>
                    {name}
                </span>
                <span className="font-mono font-bold text-slate-800">{amount}</span>
            </div>
            <div className="h-2 w-full bg-gradient-to-r from-slate-100 to-gray-100 rounded-full overflow-hidden shadow-inner">
                <div
                    className="h-full bg-gradient-to-r from-sky-400 to-indigo-500 rounded-full shadow-sm transition-all duration-500"
                    style={{ width: `${percent}%` }}
                ></div>
            </div>
        </div>
    );
}