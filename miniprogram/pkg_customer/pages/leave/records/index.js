const { request } = require('../../../../utils/request');

const STATUS_LABELS = { pending: '待审核', approved: '已批准', rejected: '已拒绝' };

Page({
  data: { records: [], loading: true },

  onLoad() { this.loadRecords(); },
  onShow() { this.loadRecords(); },

  async loadRecords() {
    this.setData({ loading: true });
    try {
      const result = await request({ url: '/api/v1/customer/leave-records', method: 'GET' });
      const records = (result || []).map(r => ({ ...r, statusLabel: STATUS_LABELS[r.status] || r.status }));
      this.setData({ records, loading: false });
    } catch (err) {
      this.setData({ records: [], loading: false });
    }
  },

  goApply() {
    wx.navigateTo({ url: '/pkg_customer/pages/leave/apply/index' });
  },
});
