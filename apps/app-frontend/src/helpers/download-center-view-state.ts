import { ref } from 'vue'

/** Stable shell state survives switching between the two App header layouts. */
export const updateCenterOpen = ref(false)
export const updateCenterTab = ref<'updates' | 'notes'>('updates')
