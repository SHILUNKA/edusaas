// 基地管理工作台
const app = getApp()
import api from '../../services/request';

Page({
    data: {
        loading: false,
        approvals: {
            discount: 0,
            refund: 0,
            expense: 0,
            leave: 0
        },
        risks: [],
        faultCount: 0,
    },

    onShow() {
        // TabBar 组件会自动初始化，无需手动调用
        this.loadData();
    },

    async loadData() {
        this.setData({ loading: true });

        const [overview, equipment] = await Promise.allSettled([
            api.get('/api/v1/base/workspace/overview'),
            api.get('/api/v1/base/equipment/fault-reports'),
        ]);

        const res = overview.status === 'fulfilled' ? overview.value : null;
        const faultReports = equipment.status === 'fulfilled' ? equipment.value : [];

        const faultCount = Array.isArray(faultReports)
            ? faultReports.filter(f => !f.resolved_at).length
            : 0;

        if (res) {
            this.setData({
                approvals: res.approvals,
                risks: res.risks,
                faultCount,
                loading: false
            });
        } else {
            this.setData({ faultCount, loading: false });
            wx.showToast({ title: '数据加载失败', icon: 'none' });
        }
    },

    onNavTo(e) {
        const url = e.currentTarget.dataset.url;
        if (url) {
            wx.navigateTo({
                url,
                fail: (err) => {
                    console.warn('跳转失败', err);
                    wx.showToast({ title: '该功能模块开发中', icon: 'none' });
                }
            });
        }
    }
});