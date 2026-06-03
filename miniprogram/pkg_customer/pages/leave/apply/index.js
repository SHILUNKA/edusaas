const { request } = require('../../../../utils/request');

Page({
  data: {
    studentName: '',
    leaveTypes: ['事假', '病假', '其他'],
    typeIndex: 0,
    startDate: '',
    endDate: '',
    reason: '',
    submitting: false,
  },

  onNameInput(e) { this.setData({ studentName: e.detail.value }); },
  onTypeChange(e) { this.setData({ typeIndex: e.detail.value }); },
  onStartDateChange(e) { this.setData({ startDate: e.detail.value }); },
  onEndDateChange(e) { this.setData({ endDate: e.detail.value }); },
  onReasonInput(e) { this.setData({ reason: e.detail.value }); },

  async onSubmit() {
    const { studentName, leaveTypes, typeIndex, startDate, endDate, reason } = this.data;
    if (!studentName.trim()) { wx.showToast({ title: '请填写学员姓名', icon: 'none' }); return; }
    if (!startDate || !endDate) { wx.showToast({ title: '请选择请假日期', icon: 'none' }); return; }
    if (reason.length < 5) { wx.showToast({ title: '请假原因至少5个字', icon: 'none' }); return; }

    this.setData({ submitting: true });
    try {
      await request({
        url: '/api/v1/customer/leave-applications',
        method: 'POST',
        data: {
          student_name: studentName,
          leave_type: leaveTypes[typeIndex],
          start_date: startDate,
          end_date: endDate,
          reason,
        },
      });
      wx.showToast({ title: '申请已提交', icon: 'success' });
      setTimeout(() => wx.navigateBack(), 1500);
    } catch (err) {
      if (err?.statusCode === 404 || err?.code === 404) {
        wx.showToast({ title: '该功能即将上线', icon: 'none' });
      } else {
        wx.showToast({ title: '提交失败，请重试', icon: 'none' });
      }
    } finally {
      this.setData({ submitting: false });
    }
  },
});
