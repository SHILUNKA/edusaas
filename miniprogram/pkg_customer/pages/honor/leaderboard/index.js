const CustomerService = require('../../../../services/CustomerService');

Page({
  data: { loading: true, honorInfo: null, recentRecords: [], monthPoints: 0 },

  onLoad(options) {
    this.participantId = options.participant_id;
    this.loadData();
  },

  async loadData() {
    try {
      const [honor, history] = await Promise.allSettled([
        CustomerService.getHonor(this.participantId),
        CustomerService.getPointsHistory({ participant_id: this.participantId, limit: 10 }),
      ]);
      const honorInfo = honor.status === 'fulfilled' ? honor.value : {};
      const records = history.status === 'fulfilled' ? (history.value?.records || []) : [];

      const now = new Date();
      const monthPoints = records
        .filter(r => new Date(r.created_at).getMonth() === now.getMonth())
        .reduce((sum, r) => sum + r.points, 0);

      const recentRecords = records.slice(0, 5).map(r => ({
        ...r,
        date: new Date(r.created_at).toLocaleDateString('zh-CN', { month: 'numeric', day: 'numeric' }),
      }));

      this.setData({ honorInfo, recentRecords, monthPoints, loading: false });
    } catch (err) {
      console.error('加载荣誉数据失败:', err);
      this.setData({ loading: false });
    }
  },
});
