<template>
	<transition name="fade">
		<div
			v-show="shown"
			ref="contextMenu"
			class="context-menu"
			:style="{
				left: left,
				top: top,
			}"
		>
			<div v-for="(option, index) in options" :key="index" @click.stop="optionClicked(option.name)">
				<hr v-if="option.type === 'divider'" class="divider" />
				<div
					v-else-if="!(isLinkedData(item) && option.name === `add_content`)"
					class="item clickable"
					role="button"
					tabindex="0"
					@keydown.enter.prevent.stop="optionClicked(option.name)"
					@keydown.space.prevent.stop="optionClicked(option.name)"
					:class="[option.color ?? 'base']"
				>
					<slot :name="option.name" />
				</div>
			</div>
		</div>
	</transition>
</template>

<script setup>
import { nextTick, onBeforeUnmount, onMounted, ref } from 'vue'

const emit = defineEmits(['menu-closed', 'option-clicked'])

const item = ref(null)
const contextMenu = ref(null)
const options = ref([])
const left = ref('0px')
const top = ref('0px')
const shown = ref(false)

defineExpose({
	showMenu: (event, passedItem, passedOptions) => {
		item.value = passedItem
		options.value = passedOptions

		// show to get dimensions
		shown.value = true

		const keyboard = event.type === 'click' && event.detail === 0
		const anchor = event.currentTarget?.getBoundingClientRect?.()
		// then, adjust position if overflowing
		nextTick(() => {
			const menuWidth = contextMenu.value?.clientWidth || 200
			const menuHeight = contextMenu.value?.clientHeight || 100
			const minFromEdge = 10
			const pageX = keyboard ? (anchor?.right ?? event.pageX) : event.pageX
			const pageY = keyboard ? (anchor?.bottom ?? event.pageY) : event.pageY

			if (pageX + menuWidth + minFromEdge >= window.innerWidth) {
				left.value =
					Math.max(
						minFromEdge,
						Math.min(window.innerWidth - menuWidth - minFromEdge, pageX - menuWidth - minFromEdge),
					) + 'px'
			} else {
				left.value = pageX + minFromEdge + 'px'
			}

			if (pageY + menuHeight + minFromEdge >= window.innerHeight) {
				top.value =
					Math.max(
						minFromEdge,
						Math.min(
							window.innerHeight - menuHeight - minFromEdge,
							pageY - menuHeight - minFromEdge,
						),
					) + 'px'
			} else {
				top.value = pageY + minFromEdge + 'px'
			}
			if (keyboard) contextMenu.value?.querySelector('[role="button"]')?.focus()
		})
	},
})

const isLinkedData = (item) => {
	if (item.instance != undefined && item.instance.linked_data) {
		return true
	} else if (item != undefined && item.linked_data) {
		return true
	}
	return false
}

const hideContextMenu = () => {
	shown.value = false
	emit('menu-closed')
}

const optionClicked = (option) => {
	emit('option-clicked', {
		item: item.value,
		option: option,
	})
	hideContextMenu()
}

const onEscKeyRelease = (event) => {
	if (event.keyCode === 27) {
		hideContextMenu()
	}
}

const handleClickOutside = (event) => {
	const elements = document.elementsFromPoint(event.clientX, event.clientY)
	if (
		contextMenu.value &&
		contextMenu.value.$el !== event.target &&
		!elements.includes(contextMenu.value.$el)
	) {
		hideContextMenu()
	}
}

onMounted(() => {
	window.addEventListener('click', handleClickOutside)
	document.body.addEventListener('keyup', onEscKeyRelease)
})

onBeforeUnmount(() => {
	window.removeEventListener('click', handleClickOutside)
	document.removeEventListener('keyup', onEscKeyRelease)
})
</script>

<style lang="scss" scoped>
.context-menu {
	background-color: var(--color-raised-bg);
	border-radius: var(--radius-md);
	box-shadow: var(--shadow-floating);
	border: 1px solid var(--color-divider);
	margin: 0;
	position: fixed;
	z-index: 1000000;
	overflow: auto;
	max-height: calc(100vh - 20px);
	max-width: calc(100vw - 20px);
	padding: var(--gap-sm);

	.item {
		align-items: center;
		color: var(--color-base);
		cursor: pointer;
		display: flex;
		gap: var(--gap-sm);
		padding: var(--gap-sm);
		border-radius: var(--radius-sm);

		&:focus-visible,
		&:hover,
		&:active {
			&.base {
				background-color: var(--color-button-bg);
				color: var(--color-contrast);
			}

			&.primary {
				background-color: var(--color-brand);
				color: var(--color-accent-contrast);
				font-weight: bold;
			}

			&.danger {
				background-color: var(--color-red);
				color: var(--color-accent-contrast);
				font-weight: bold;
			}

			&.contrast {
				background-color: var(--color-orange);
				color: var(--color-accent-contrast);
				font-weight: bold;
			}
		}
	}

	.divider {
		border: 1px solid var(--color-divider);
		margin: var(--gap-sm);
		pointer-events: none;
	}
}

.fade-enter-active,
.fade-leave-active {
	transition: opacity 0.2s ease-in-out;
}

.fade-enter-from,
.fade-leave-to {
	opacity: 0;
}
</style>
