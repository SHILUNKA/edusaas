const CustomerService = require('../../../services/CustomerService');

Page({
  data: { loading: true, notice: null },

  onLoad(options) {
    this.noticeId = options.id;
    this.loadNotice();
  },

  async loadNotice() {
    try {
      const notices = await CustomerService.getNotices();
      const notice = (notices || []).find(n => String(n.id) === String(this.noticeId));
      this.setData({ notice: notice || null, loading: false });
    } catch (err) {
      console.error('加载消息失败:', err);
      this.setData({ loading: false });
    }
  },

  goBack() { wx.navigateBack(); },
});
