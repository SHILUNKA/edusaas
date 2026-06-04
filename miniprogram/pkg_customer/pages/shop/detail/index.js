const CustomerService = require('../../../services/CustomerService');

Page({
  data: {
    tier: null,
    loading: true,
    buying: false,
  },

  onLoad(options) {
    this.tierId = options.id;
    this.loadTier();
  },

  async loadTier() {
    try {
      const tiers = await CustomerService.getMembershipTiers();
      const tier = (tiers || []).find(t => t.id === this.tierId);
      if (!tier) { this.setData({ loading: false }); return; }
      const price = (tier.price_in_cents / 100).toFixed(2);
      const typeLabel = tier.tier_type === 'usage_based'
        ? `${tier.usage_count} 课时`
        : `有效期 ${tier.duration_days} 天`;
      this.setData({ tier: { ...tier, price, typeLabel }, loading: false });
    } catch (err) {
      console.error('加载套餐失败:', err);
      wx.showToast({ title: '加载失败', icon: 'none' });
      this.setData({ loading: false });
    }
  },

  async onBuy() {
    const { tier, buying } = this.data;
    if (!tier || buying) return;

    const confirmed = await new Promise(resolve => {
      wx.showModal({
        title: '确认购买',
        content: `${tier.name_key} · ${tier.typeLabel}\n价格：¥${tier.price}`,
        confirmText: '去支付',
        success: res => resolve(res.confirm),
      });
    });
    if (!confirmed) return;

    this.setData({ buying: true });
    wx.showLoading({ title: '创建订单...' });
    try {
      const order = await CustomerService.createOrder({
        name: tier.name_key,
        total_amount: tier.price_in_cents / 100,
        description: `${tier.name_key} · ${tier.typeLabel}`,
      });
      wx.hideLoading();
      if (order && order.id) {
        wx.navigateTo({ url: `/pkg_customer/pages/profile/orders/detail/index?id=${order.id}` });
      }
    } catch (err) {
      wx.hideLoading();
      wx.showToast({ title: '创建订单失败', icon: 'none' });
    } finally {
      this.setData({ buying: false });
    }
  },
});
