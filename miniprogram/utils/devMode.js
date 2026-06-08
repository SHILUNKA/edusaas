// utils/devMode.js
// 开发态自动登录开关的唯一来源:按小程序运行环境自动切换,
// 仅在开发版/体验版(develop/trial)启用,正式版(release)一律关闭,
// 杜绝上线后旁路真实登录链路。取不到环境信息时按生产处理(fail-closed)。
function isDevAutoLogin() {
  try {
    const { miniProgram } = wx.getAccountInfoSync();
    return miniProgram.envVersion !== 'release';
  } catch (e) {
    return false;
  }
}

module.exports = { isDevAutoLogin };
