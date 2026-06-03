// Soft Card Component Logic
Component({
    options: {
        multipleSlots: true,
        styleIsolation: 'apply-shared'
    },

    properties: {
        variant: {
            type: String,
            value: 'blue' // blue | pink | green | purple | white
        },
        padding: {
            type: String,
            value: 'md' // sm | md | lg
        },
        hover: {
            type: Boolean,
            value: true
        },
        customClass: {
            type: String,
            value: ''
        }
    },

    data: {
        paddingMap: {
            sm: '32rpx',
            md: '48rpx',
            lg: '64rpx'
        }
    },

    methods: {
        onCardClick(e) {
            this.triggerEvent('cardclick', e);
        }
    }
});
