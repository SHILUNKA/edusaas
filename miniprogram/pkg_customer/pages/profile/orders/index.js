// pkg_customer/pages/profile/orders/index.js
const CustomerService = require('../../../../services/CustomerService');

const STATUS_FILTERS = [
  [],                               // 全部
  ['pending', 'partial_paid'],      // 待付款
  ['paid'],                         // 已支付
  ['completed'],                    // 已完成
  ['cancelled', 'refunded'],        // 已取消
];

const STATUS_LABELS = {
  pending: '待付款', partial_paid: '部分付款', paid: '已支付',
  completed: '已完成', cancelled: '已取消', refunded: '已退款',
};

Page({
  data: {
    allOrders: [],
    displayOrders: [],
    loading: true,
    tabs: ['全部', '待付款', '已支付', '已完成', '已取消'],
    activeTab: 0
  },

  onLoad() {
    this.loadOrders();
  },

  async loadOrders() {
    this.setData({ loading: true });
    try {
      const raw = await CustomerService.getOrders();
      const allOrders = (raw || []).map(o => ({
        ...o,
        statusLabel: STATUS_LABELS[o.status] || o.status,
      }));
      this.setData({ allOrders, loading: false });
      this.applyFilter(this.data.activeTab);
    } catch (err) {
      console.error('加载订单失败:', err);
      wx.showToast({ title: '加载订单失败', icon: 'none' });
      this.setData({ loading: false });
    }
  },

  applyFilter(tabIndex) {
    const filter = STATUS_FILTERS[tabIndex] || [];
    const displayOrders = filter.length === 0
      ? this.data.allOrders
      : this.data.allOrders.filter(o => filter.includes(o.status));
    this.setData({ displayOrders, activeTab: tabIndex });
  },

  onTabChange(e) {
    this.applyFilter(e.currentTarget.dataset.index);
  },

  onOrderDetail(e) {
    const { id } = e.currentTarget.dataset;
    wx.navigateTo({
      url: `./detail/index?id=${id}`
    });
  },

  onPullDownRefresh() {
    this.loadOrders().then(() => {
      wx.stopPullDownRefresh();
    });
  }
});
