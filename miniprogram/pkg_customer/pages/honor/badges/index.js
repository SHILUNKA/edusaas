// pkg_customer/pages/honor/badges/index.js
Page({
  data: {
    participant_id: '',
    loading: true,
    badges: [],
    unlockedCount: 0,
    totalCount: 0
  },

  onLoad(options) {
    const { participant_id } = options;
    if (participant_id) {
      this.setData({ participant_id });
      this.loadBadges();
    }
  },

  async loadBadges() {
    try {
      wx.showLoading({ title: '加载中...' });

      const result = await CustomerService.getHonor(this.data.participant_id);
      const badges = result?.badges || [];
      const unlockedCount = badges.filter(b => b.unlocked).length;
      this.setData({ badges, unlockedCount, totalCount: badges.length, loading: false });
    } catch (error) {
      console.error('Failed to load badges:', error);
      wx.showToast({
        title: '加载失败',
        icon: 'none'
      });
    } finally {
      wx.hideLoading();
    }
  },

  /**
   * 查看勋章详情
   */
  onBadgeTap(e) {
    const { badge } = e.currentTarget.dataset;

    wx.showModal({
      title: badge.name,
      content: `${badge.description}\n\n${badge.unlocked ? `获得时间: ${badge.unlocked_at}` : `进度: ${badge.progress.current}/${badge.progress.target}`}`,
      showCancel: false
    });
  }
});
