// pkg_customer/pages/profile/orders/detail/index.js
const CustomerService = require('../../../../services/CustomerService');
const { request } = require('../../../../../utils/request');

const STATUS_LABELS = {
  pending: '待支付',
  partial_paid: '部分已付',
  paid: '已支付',
  completed: '已完成',
  refunded: '已退款',
  cancelled: '已取消',
};
const STATUS_ICONS = {
  pending: '⏳',
  partial_paid: '💰',
  paid: '✅',
  completed: '🎉',
  refunded: '↩️',
  cancelled: '❌',
};
const CHANNEL_LABELS = {
  wechat_pay: '微信支付',
  cash: '现金',
  bank_transfer: '银行转账',
  alipay: '支付宝',
};

Page({
  data: {
    orderId: '',
    order: {},
    items: [],
    payments: [],
    loading: true,
    paying: false,
    showPayButton: false,
    statusLabel: '',
    statusIcon: '',
  },

  onLoad(options) {
    const { id } = options;
    if (!id) {
      wx.showToast({ title: '订单ID缺失', icon: 'none' });
      wx.navigateBack();
      return;
    }
    this.setData({ orderId: id });
    this.loadOrderDetail(id);
  },

  async loadOrderDetail(orderId) {
    this.setData({ loading: true });
    try {
      // Fetch orders list and find this one
      const orders = await CustomerService.getOrders();
      const order = (orders || []).find(o => o.id === orderId);
      if (!order) {
        this.setData({ loading: false });
        return;
      }

      // Fetch payment records
      let payments = [];
      try {
        const payRes = await request({
          url: `/finance/payments?order_id=${orderId}`,
          method: 'GET',
        });
        payments = (payRes || []).map(p => ({
          ...p,
          amount: (p.amount_cents / 100).toFixed(2),
          channel_label: CHANNEL_LABELS[p.channel] || p.channel,
          status_label: p.status === 'VERIFIED' ? '已确认' : '待确认',
          created_at_fmt: p.created_at ? new Date(p.created_at).toLocaleDateString('zh-CN') : '',
        }));
      } catch (e) {
        // payment records optional
      }

      // Compute display values
      const totalAmount = (order.total_amount_cents / 100).toFixed(2);
      const paidAmount = (order.paid_amount_cents / 100).toFixed(2);
      const discountAmount = ((order.discount_amount_cents || 0) / 100).toFixed(2);
      const finalAmount = ((order.total_amount_cents - (order.discount_amount_cents || 0)) / 100).toFixed(2);
      const remainingAmount = Math.max(0, (order.total_amount_cents - (order.discount_amount_cents || 0) - order.paid_amount_cents) / 100).toFixed(2);

      const showPayButton = ['pending', 'partial_paid'].includes(order.status) && parseFloat(remainingAmount) > 0;

      this.setData({
        order: {
          ...order,
          total_amount: totalAmount,
          paid_amount: paidAmount,
          discount_amount: discountAmount,
          final_amount: finalAmount,
          remaining_amount: remainingAmount,
          created_at_fmt: order.created_at ? new Date(order.created_at).toLocaleDateString('zh-CN') : '',
        },
        items: (order.items || []),
        payments,
        loading: false,
        showPayButton,
        statusLabel: STATUS_LABELS[order.status] || order.status,
        statusIcon: STATUS_ICONS[order.status] || '📋',
      });
    } catch (err) {
      console.error('loadOrderDetail failed:', err);
      wx.showToast({ title: '加载失败', icon: 'none' });
      this.setData({ loading: false });
    }
  },

  async onPay() {
    const { orderId, order } = this.data;
    if (this.data.paying) return;
    this.setData({ paying: true });

    try {
      // Request prepayId from server
      const prepayData = await request({
        url: '/finance/prepay',
        method: 'POST',
        data: {
          order_id: orderId,
          description: order.description || '课程支付',
        },
      });

      if (!prepayData || !prepayData.prepay_id) {
        wx.showToast({ title: '获取支付参数失败', icon: 'none' });
        return;
      }

      // Invoke WeChat Pay
      await new Promise((resolve, reject) => {
        wx.requestPayment({
          timeStamp: prepayData.timestamp,
          nonceStr: prepayData.nonce_str,
          package: prepayData.package,
          signType: prepayData.sign_type,
          paySign: prepayData.pay_sign,
          success: resolve,
          fail: reject,
        });
      });

      wx.showToast({ title: '支付成功', icon: 'success' });
      // Reload to show updated status
      setTimeout(() => this.loadOrderDetail(orderId), 1500);

    } catch (err) {
      if (err && err.errMsg && err.errMsg.includes('cancel')) {
        wx.showToast({ title: '已取消支付', icon: 'none' });
      } else {
        wx.showToast({ title: '支付失败，请重试', icon: 'none' });
      }
    } finally {
      this.setData({ paying: false });
    }
  },
});
