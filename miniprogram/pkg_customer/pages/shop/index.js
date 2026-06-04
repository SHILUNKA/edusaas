// pkg_customer/pages/shop/index.js
const CustomerService = require('../../../services/CustomerService');

Page({
  data: {
    tiers: [],
    loading: true,
    banners: [
      { image: '/images/shop-banner.png', title: '会员特惠' }
    ]
  },

  onLoad() {
    this.loadProducts();
  },

  async loadProducts() {
    this.setData({ loading: true });
    try {
      const tiers = await CustomerService.getMembershipTiers();
      this.setData({
        tiers: tiers || [],
        loading: false
      });
    } catch (err) {
      console.error('加载商品失败:', err);
      wx.showToast({ title: '加载失败', icon: 'none' });
      this.setData({ loading: false });
    }
  },

  async onBuy(e) {
    const { id } = e.currentTarget.dataset;
    const tier = this.data.tiers.find(t => t.id === id);
    if (!tier) return;

    const price = (tier.price_in_cents / 100).toFixed(2);
    const typeLabel = tier.tier_type === 'usage_based'
      ? `${tier.usage_count}课时`
      : `有效期${tier.duration_days}天`;

    const confirmed = await new Promise(resolve => {
      wx.showModal({
        title: '确认购买',
        content: `${tier.name_key} · ${typeLabel}\n价格：¥${price}`,
        confirmText: '去支付',
        success: res => resolve(res.confirm),
      });
    });

    if (!confirmed) return;

    wx.showLoading({ title: '创建订单...' });
    try {
      const order = await CustomerService.createOrder({
        name: tier.name_key,
        total_amount: tier.price_in_cents / 100,
        description: `${tier.name_key} · ${typeLabel}`,
      });

      wx.hideLoading();
      if (order && order.id) {
        wx.navigateTo({
          url: `/pkg_customer/pages/profile/orders/detail/index?id=${order.id}`,
        });
      }
    } catch (err) {
      wx.hideLoading();
      wx.showToast({ title: '创建订单失败', icon: 'none' });
      console.error('createOrder failed:', err);
    }
  },

  onPullDownRefresh() {
    this.loadProducts().then(() => {
      wx.stopPullDownRefresh();
    });
  }
});
