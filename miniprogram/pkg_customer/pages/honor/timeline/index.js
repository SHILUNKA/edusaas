const CustomerService = require('../../../../services/CustomerService');

Page({
  data: { loading: true, groups: [] },

  onLoad(options) {
    this.participantId = options.participant_id;
    this.loadTimeline();
  },

  async loadTimeline() {
    try {
      const result = await CustomerService.getPointsHistory({
        participant_id: this.participantId,
        limit: 50,
      });
      const records = result?.records || [];

      // 按日期分组
      const dateMap = {};
      records.forEach(r => {
        const d = new Date(r.created_at);
        const dateKey = d.toLocaleDateString('zh-CN', { year: 'numeric', month: 'numeric', day: 'numeric' });
        const time = `${String(d.getHours()).padStart(2,'0')}:${String(d.getMinutes()).padStart(2,'0')}`;
        if (!dateMap[dateKey]) dateMap[dateKey] = [];
        dateMap[dateKey].push({ ...r, time });
      });

      const groups = Object.keys(dateMap).map(date => ({ date, items: dateMap[date] }));
      this.setData({ groups, loading: false });
    } catch (err) {
      console.error('加载时间线失败:', err);
      this.setData({ loading: false });
    }
  },
});
