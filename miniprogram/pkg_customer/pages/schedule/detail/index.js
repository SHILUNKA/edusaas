// pkg_customer/pages/schedule/detail/index.js
const CustomerService = require('../../../services/CustomerService');

const STATUS_LABELS = {
  upcoming: '待上课', signed_in: '已签到', completed: '已完成', cancelled: '已取消',
};

Page({
  data: { classId: '', participantId: '', classDetail: null, loading: true, loadFailed: false },

  onLoad(options) {
    const { id, participant_id } = options;
    this.setData({ classId: id, participantId: participant_id });
    if (id) this.loadClassDetail();
  },

  async loadClassDetail() {
    try {
      wx.showLoading({ title: '加载中...' });
      const result = await CustomerService.getSchedule({ participant_id: this.data.participantId });
      const classes = result?.classes || result || [];
      const classDetail = classes.find(c => c.id === this.data.classId);
      if (classDetail) {
        this.setData({
          classDetail: { ...classDetail, statusLabel: STATUS_LABELS[classDetail.status] || classDetail.status },
          loading: false,
        });
      } else {
        this.setData({ loading: false, loadFailed: true });
      }
    } catch (error) {
      console.error('Failed to load class detail:', error);
      this.setData({ loading: false, loadFailed: true });
    } finally {
      wx.hideLoading();
    }
  },
});
