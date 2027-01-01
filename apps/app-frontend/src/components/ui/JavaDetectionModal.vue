<template>
	<ModalWrapper
		ref="detectJavaModal"
		:header="$t('blockera.localized.ru.8b257e2d2776')"
		:show-ad-on-close="false"
	>
		<div class="auto-detect-modal">
			<div class="table">
				<div class="table-row table-head">
					<div class="table-cell table-text">{{ $t('blockera.localized.ru.97c248cbe048') }}</div>
					<div class="table-cell table-text">{{ $t('blockera.localized.ru.1b46c650da43') }}</div>
					<div class="table-cell table-text">{{ $t('blockera.localized.ru.4fe9c0675c39') }}</div>
				</div>
				<div v-for="javaInstall in chosenInstallOptions" :key="javaInstall.path" class="table-row">
					<div class="table-cell table-text">
						<span>{{ javaInstall.version }}</span>
					</div>
					<div v-tooltip="javaInstall.path" class="table-cell table-text">
						<span>{{ javaInstall.path }}</span>
					</div>
					<div class="table-cell table-text manage">
						<Button v-if="currentSelected.path === javaInstall.path" disabled
							><CheckIcon /> {{ $t('blockera.localized.ru.7418296d31f5') }}</Button
						>
						<Button v-else @click="setJavaInstall(javaInstall)"
							><PlusIcon /> {{ $t('blockera.ui.78b7c9f6d6d7') }}</Button
						>
					</div>
				</div>
				<div v-if="chosenInstallOptions.length === 0" class="table-row entire-row">
					<div class="table-cell table-text">{{ $t('blockera.localized.ru.acae13ba51b8') }}</div>
				</div>
			</div>
			<div class="input-group push-right">
				<Button @click="$refs.detectJavaModal.hide()">
					<XIcon />
					{{ $t('blockera.ui.bbfa773e5a63') }}
				</Button>
			</div>
		</div>
	</ModalWrapper>
</template>
<script setup>
import { CheckIcon, PlusIcon, XIcon } from '@modrinth/assets'
import { Button, injectNotificationManager } from '@modrinth/ui'
import { ref } from 'vue'

import ModalWrapper from '@/components/ui/modal/ModalWrapper.vue'
import { trackEvent } from '@/helpers/analytics'
import { find_filtered_jres } from '@/helpers/jre.js'

const { handleError } = injectNotificationManager()

const chosenInstallOptions = ref([])
const detectJavaModal = ref(null)
const currentSelected = ref({})

defineExpose({
	show: async (version, currentSelectedJava) => {
		chosenInstallOptions.value =
			(await find_filtered_jres(version).catch((error) => {
				handleError(error)
				return []
			})) ?? []

		currentSelected.value = currentSelectedJava
		if (!currentSelected.value) {
			currentSelected.value = { path: '', version: '' }
		}

		detectJavaModal.value.show()
	},
})

const emit = defineEmits(['submit'])

function setJavaInstall(javaInstall) {
	emit('submit', javaInstall)
	detectJavaModal.value.hide()
	trackEvent('JavaAutoDetect', {
		path: javaInstall.path,
		version: javaInstall.version,
	})
}
</script>
<style lang="scss" scoped>
.auto-detect-modal {
	.table {
		.table-row {
			grid-template-columns: 1fr 4fr min-content;
		}

		span {
			display: inherit;
			align-items: center;
			justify-content: center;
		}

		padding: 0.5rem;
	}
}

.manage {
	display: flex;
	gap: 0.5rem;
}
</style>
