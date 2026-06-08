// CustomerService.js - C端用户相关API服务
const { request } = require('../utils/request');

class CustomerService {
    /**
     * 获取C端用户档案(包含所有学员及荣誉信息)
     */
    async getProfile() {
        return request({
            url: '/customer/profile',
            method: 'GET'
        });
    }

    /**
     * 获取学员课表
     * @param {Object} params - 查询参数
     * @param {string} params.participant_id - 学员ID
     * @param {string} params.start_date - 开始日期 (可选)
     * @param {string} params.end_date - 结束日期 (可选)
     * @param {string} params.status - 状态筛选 (可选: upcoming|completed)
     */
    async getSchedule(params) {
        return request({
            url: '/customer/schedule',
            method: 'GET',
            data: params
        });
    }

    /**
     * GET课时余额
     * @param {string} participantId - 学员ID
     */
    async getCourseBalance(participantId) {
        return request({
            url: '/customer/course-balance',
            method: 'GET',
            data: { participant_id: participantId }
        });
    }

    /**
     * 获取荣誉信息
     * @param {string} participantId - 学员ID
     */
    async getHonor(participantId) {
        return request({
            url: '/customer/honor',
            method: 'GET',
            data: { participant_id: participantId }
        });
    }

    /**
     * 获取积分明细
     * @param {Object} params - 查询参数
     * @param {string} params.participant_id - 学员ID
     * @param {string} params.start_date - 开始日期 (可选)
     * @param {string} params.end_date - 结束日期 (可选)
     * @param {number} params.page - 页码 (可选)
     * @param {number} params.limit - 每页数量 (可选)
     */
    async getPointsHistory(params) {
        return request({
            url: '/customer/points-history',
            method: 'GET',
            data: params
        });
    }

    /**
     * 获取用户订单记录
     */
    async getOrders() {
        return request({
            url: '/customer/orders',
            method: 'GET'
        });
    }

    /**
     * 获取可用会员/产品列表 (商城页)
     */
    async getMembershipTiers() {
        return request({
            url: '/customer/membership-tiers',
            method: 'GET'
        });
    }

    /**
     * 获取系统通知/公告
     */
    async getNotices() {
        return request({
            url: '/customer/notices',
            method: 'GET'
        });
    }

    /**
     * 获取学员成长报告
     * @param {string} participantId - 学员ID
     */
    async getReport(participantId) {
        return request({
            url: '/customer/report',
            method: 'GET',
            data: { participant_id: participantId }
        });
    }

    /**
     * C端购买课程套餐/会员（创建订单）
     * 走 C 端专属接口 /customer/orders：base_id/hq_id 由后端从 customers 表反查，
     * 金额由后端按 name_key 反查权威价格（前端传入的金额不被信任）。
     * @param {Object} params
     * @param {string} params.name - 商品标识（会员卡 name_key）
     * @param {string} params.description - 描述（仅展示用）
     */
    async createOrder(params) {
        return request({
            url: '/customer/orders',
            method: 'POST',
            data: {
                name: params.name,
                description: params.description || params.name,
            }
        });
    }
}

module.exports = new CustomerService();
