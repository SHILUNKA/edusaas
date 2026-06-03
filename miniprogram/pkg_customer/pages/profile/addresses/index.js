const { request } = require('../../../../utils/request');

Page({
  data: { addresses: [], loading: true },

  onLoad() {
    this.loadAddresses();
  },

  async loadAddresses() {
    this.setData({ loading: true });
    try {
      const result = await request({ url: '/api/v1/customer/addresses', method: 'GET' });
      this.setData({ addresses: result || [], loading: false });
    } catch (err) {
      this.setData({ addresses: [], loading: false });
    }
  },

  onAdd() {
    wx.showToast({ title: '地址管理功能即将上线', icon: 'none' });
  },
});
