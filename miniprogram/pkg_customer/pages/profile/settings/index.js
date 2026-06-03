Page({
  data: {},

  onLogout() {
    wx.showModal({
      title: '确认退出',
      content: '退出登录后需要重新扫码登录',
      confirmText: '退出',
      confirmColor: '#ef4444',
      success: res => {
        if (res.confirm) {
          wx.clearStorageSync();
          wx.reLaunch({ url: '/pages/login/index' });
        }
      },
    });
  },
});
