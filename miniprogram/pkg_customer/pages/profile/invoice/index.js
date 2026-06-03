Page({
  data: {},

  onContact() {
    wx.showModal({
      title: '联系客服',
      content: '即将拨打客服电话，是否继续？',
      confirmText: '拨打',
      success: res => {
        if (res.confirm) {
          wx.makePhoneCall({ phoneNumber: '400-000-0000' });
        }
      },
    });
  },
});
