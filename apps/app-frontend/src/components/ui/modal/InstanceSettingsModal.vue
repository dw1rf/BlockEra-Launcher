<script setup lang="ts">
import {
	ChevronRightIcon,
	CodeIcon,
	CoffeeIcon,
	InfoIcon,
	MonitorIcon,
	WrenchIcon,
} from '@modrinth/assets'
import { defineMessage, TabbedModal, type TabbedModalTab, useVIntl } from '@modrinth/ui'
import { ref } from 'vue'

import GeneralSettings from '@/components/ui/instance_settings/GeneralSettings.vue'
import HooksSettings from '@/components/ui/instance_settings/HooksSettings.vue'
import InstallationSettings from '@/components/ui/instance_settings/InstallationSettings.vue'
import JavaSettings from '@/components/ui/instance_settings/JavaSettings.vue'
import WindowSettings from '@/components/ui/instance_settings/WindowSettings.vue'
import ModalWrapper from '@/components/ui/modal/ModalWrapper.vue'

import type { InstanceSettingsTabProps } from '../../../helpers/types'

const { formatMessage } = useVIntl()

const props = defineProps<InstanceSettingsTabProps>()

const tabs: TabbedModalTab<InstanceSettingsTabProps>[] = [
	{
		name: defineMessage({
			id: 'instance.settings.tabs.general',
			defaultMessage: 'General',
		}),
		icon: InfoIcon,
		content: GeneralSettings,
	},
	{
		name: defineMessage({
			id: 'instance.settings.tabs.installation',
			defaultMessage: 'Installation',
		}),
		icon: WrenchIcon,
		content: InstallationSettings,
	},
	{
		name: defineMessage({
			id: 'instance.settings.tabs.window',
			defaultMessage: 'Window',
		}),
		icon: MonitorIcon,
		content: WindowSettings,
	},
	{
		name: defineMessage({
			id: 'instance.settings.tabs.java',
			defaultMessage: 'Java and memory',
		}),
		icon: CoffeeIcon,
		content: JavaSettings,
	},
	{
		name: defineMessage({
			id: 'instance.settings.tabs.hooks',
			defaultMessage: 'Launch hooks',
		}),
		icon: CodeIcon,
		content: HooksSettings,
	},
]

const modal = ref()

function show() {
	modal.value.show()
}

defineExpose({ show })

const titleMessage = defineMessage({
	id: 'instance.settings.title',
	defaultMessage: 'Settings',
})
</script>
<template>
	<ModalWrapper ref="modal" class="instance-settings-cinematic">
		<template #title>
			<span class="flex items-center gap-2 text-lg font-semibold text-primary">
				{{ instance.name }} <ChevronRightIcon />
				<span class="font-extrabold text-contrast">{{ formatMessage(titleMessage) }}</span>
			</span>
		</template>

		<TabbedModal
			:tabs="
				tabs
					.filter(
						(tab) =>
							instance.loader !== 'horizon' ||
							![JavaSettings, HooksSettings, WindowSettings].some(
								(content) => content === tab.content,
							),
					)
					.map((tab) => ({ ...tab, props }))
			"
		/>
	</ModalWrapper>
</template>

<style scoped>
:deep(.instance-settings-cinematic .modal-body) {
	border: 1px solid rgba(255, 255, 255, 0.11);
	background: #101521 !important;
	box-shadow: 0 24px 70px rgba(0, 0, 0, 0.48) !important;
}

:deep(.instance-settings-cinematic .modal-body > div:first-child) {
	border-color: rgba(255, 255, 255, 0.08) !important;
	background: rgba(5, 8, 15, 0.42);
}

:deep(.instance-settings-cinematic .tabbed-modal-content) {
	padding: 0.8rem 1.25rem 1.5rem;
}
</style>
