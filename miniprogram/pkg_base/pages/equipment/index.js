import api from '../../../services/request';

Page({
  data: {
    activeTab: 0,
    equipmentList: [],
    faultReports: [],
    loading: false,
    showFaultModal: false,
    selectedEquipment: null,
    faultDesc: '',
    faultSeverity: 'medium',
    submitting: false,
  },

  onLoad() {
    this.loadAll();
  },

  onShow() {
    this.loadAll();
  },

  async loadAll() {
    this.setData({ loading: true });
    const [equip, faults] = await Promise.allSettled([
      api.get('/api/v1/base/equipment'),
      api.get('/api/v1/base/equipment/fault-reports'),
    ]);
    this.setData({
      equipmentList: equip.status === 'fulfilled' ? (equip.value || []) : [],
      faultReports: faults.status === 'fulfilled' ? (faults.value || []) : [],
      loading: false,
    });
  },

  switchTab(e) {
    this.setData({ activeTab: e.currentTarget.dataset.index });
  },

  onReportFault(e) {
    const equipment = e.currentTarget.dataset.equipment;
    this.setData({
      selectedEquipment: equipment,
      showFaultModal: true,
      faultDesc: '',
      faultSeverity: 'medium',
    });
  },

  onDescInput(e) {
    this.setData({ faultDesc: e.detail.value });
  },

  onSeverityTap(e) {
    this.setData({ faultSeverity: e.currentTarget.dataset.severity });
  },

  cancelModal() {
    this.setData({ showFaultModal: false, selectedEquipment: null });
  },

  async submitFault() {
    const { selectedEquipment, faultDesc, faultSeverity } = this.data;
    if (!faultDesc.trim()) {
      wx.showToast({ title: '请填写故障描述', icon: 'none' });
      return;
    }
    this.setData({ submitting: true });
    try {
      await api.post('/api/v1/base/equipment/fault-reports', {
        equipment_id: selectedEquipment.id,
        description: faultDesc,
        severity: faultSeverity,
      });
      wx.showToast({ title: '上报成功', icon: 'success' });
      this.setData({ showFaultModal: false, selectedEquipment: null });
      this.loadAll();
    } catch (err) {
      console.error('上报故障失败:', err);
      wx.showToast({ title: '上报失败，请重试', icon: 'none' });
    } finally {
      this.setData({ submitting: false });
    }
  },

  onPullDownRefresh() {
    this.loadAll().then(() => wx.stopPullDownRefresh());
  },

  formatTime(ts) {
    if (!ts) return '';
    const d = new Date(ts);
    return `${d.getMonth() + 1}/${d.getDate()} ${String(d.getHours()).padStart(2,'0')}:${String(d.getMinutes()).padStart(2,'0')}`;
  },
});
