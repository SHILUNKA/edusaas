// Soft Button Component Logic
Component({
    options: {
        multipleSlots: true,
        styleIsolation: 'apply-shared'
    },

    properties: {
        text: {
            type: String,
            value: ''
        },
        variant: {
            type: String,
            value: 'blue' // blue | pink | green
        },
        size: {
            type: String,
            value: 'md' // sm | md | lg
        },
        icon: {
            type: String,
            value: ''
        },
        disabled: {
            type: Boolean,
            value: false
        },
        customClass: {
            type: String,
            value: ''
        }
    },

    methods: {
        onButtonClick(e) {
            if (!this.data.disabled) {
                this.triggerEvent('buttonclick', e);
            }
        }
    }
});
