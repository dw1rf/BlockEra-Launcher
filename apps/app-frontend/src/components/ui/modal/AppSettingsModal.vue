<script setup lang="ts">
import {
	BlockEraLogo,
	CoffeeIcon,
	DownloadIcon,
	GameIcon,
	GaugeIcon,
	LanguagesIcon,
	PaintbrushIcon,
	ReportIcon,
	SettingsIcon,
	ShieldIcon,
	SpinnerIcon,
} from '@modrinth/assets'
import {
	Button,
	commonMessages,
	defineMessage,
	defineMessages,
	ProgressBar,
	TabbedModal,
	useVIntl,
} from '@modrinth/ui'
import { getVersion } from '@tauri-apps/api/app'
import { platform as getOsPlatform, version as getOsVersion } from '@tauri-apps/plugin-os'
import { computed, nextTick, ref } from 'vue'

import ModalWrapper from '@/components/ui/modal/ModalWrapper.vue'
import AboutBlockEraSettings from '@/components/ui/settings/AboutBlockEraSettings.vue'
import AppearanceSettings from '@/components/ui/settings/AppearanceSettings.vue'
import DefaultInstanceSettings from '@/components/ui/settings/DefaultInstanceSettings.vue'
import FeatureFlagSettings from '@/components/ui/settings/FeatureFlagSettings.vue'
import JavaSettings from '@/components/ui/settings/JavaSettings.vue'
import LanguageSettings from '@/components/ui/settings/LanguageSettings.vue'
import PrivacySettings from '@/components/ui/settings/PrivacySettings.vue'
import ResourceManagementSettings from '@/components/ui/settings/ResourceManagementSettings.vue'
import { useAppSettings } from '@/composables/use-app-settings'
import {
	availableUpdate,
	checkingState,
	checkLauncherUpdate,
	formatUpdaterError,
	installLauncherUpdate,
	installState,
	updateError,
	updateState,
} from '@/helpers/update.js'
import { injectAppUpdateDownloadProgress } from '@/providers/download-progress.ts'
import { useTheming } from '@/store/state'

const updateModalView = ref<InstanceType<typeof ModalWrapper>>()
const emit = defineEmits<{ openOnboarding: [] }>()

const initUpdateModal = async () => {
	updateModalView.value?.show()
	await checkLauncherUpdate()
}

const initDownload = async () => {
	try {
		await installLauncherUpdate()
	} catch (error) {
		if (!updateError.value) updateError.value = formatUpdaterError(error)
	}
}

const closeUpdateModal = () => updateModalView.value?.hide()

const themeStore = useTheming()

const { formatMessage } = useVIntl()

const devModeCounter = ref(0)

const developerModeEnabled = defineMessage({
	id: 'app.settings.developer-mode-enabled',
	defaultMessage: 'Developer mode enabled.',
})

const tabs = [
	{
		name: defineMessage({
			id: 'blockera.settings.tabs.interface',
			defaultMessage: 'Interface',
		}),
		icon: PaintbrushIcon,
		content: AppearanceSettings,
	},
	{
		name: defineMessage({
			id: 'blockera.settings.tabs.language',
			defaultMessage: 'Language',
		}),
		icon: LanguagesIcon,
		content: LanguageSettings,
		badge: commonMessages.beta,
	},
	{
		name: defineMessage({
			id: 'blockera.settings.tabs.privacy',
			defaultMessage: 'Privacy',
		}),
		icon: ShieldIcon,
		content: PrivacySettings,
	},
	{
		name: defineMessage({
			id: 'blockera.settings.tabs.java',
			defaultMessage: 'Java',
		}),
		icon: CoffeeIcon,
		content: JavaSettings,
	},
	{
		name: defineMessage({
			id: 'blockera.settings.tabs.game-launch',
			defaultMessage: 'Game launch',
		}),
		icon: GameIcon,
		content: DefaultInstanceSettings,
	},
	{
		name: defineMessage({
			id: 'blockera.settings.tabs.storage',
			defaultMessage: 'Files and downloads',
		}),
		icon: GaugeIcon,
		content: ResourceManagementSettings,
	},
	{
		name: defineMessage({
			id: 'app.settings.tabs.feature-flags',
			defaultMessage: 'Feature flags',
		}),
		icon: ReportIcon,
		content: FeatureFlagSettings,
		developerOnly: true,
	},
	{
		name: defineMessage({
			id: 'blockera.settings.tabs.about',
			defaultMessage: 'About BlockEra',
		}),
		icon: BlockEraLogo,
		content: AboutBlockEraSettings,
		props: { onOpenOnboarding: openOnboarding },
	},
]

const modal = ref()

function show() {
	modal.value.show()
}

function hide() {
	modal.value?.hide()
}

async function openOnboarding() {
	hide()
	await nextTick()
	emit('openOnboarding')
}

function toggle(event?: MouseEvent) {
	modal.value?.toggle(event)
}

const isOpen = computed(() => modal.value?.isOpen ?? false)

defineExpose({ show, hide, toggle, isOpen })

const { progress, version: downloadingVersion } = injectAppUpdateDownloadProgress()

const version = await getVersion()
const osPlatform = getOsPlatform()
const osVersion = getOsVersion()
const { settings, saveState, saveError, saveLabel, saveKey, retrySave } = await useAppSettings()

function devModeCount() {
	devModeCounter.value++
	if (devModeCounter.value > 5) {
		themeStore.devMode = !themeStore.devMode
		settings.value.developer_mode = !!themeStore.devMode
		void saveKey('developer_mode', settings.value.developer_mode)
		devModeCounter.value = 0

		if (!themeStore.devMode && tabs[modal.value.selectedTab].developerOnly) {
			modal.value.setTab(0)
		}
	}
}

const messages = defineMessages({
	downloading: {
		id: 'app.settings.downloading',
		defaultMessage: 'Downloading v{version}',
	},
})
</script>
<template>
	<ModalWrapper
		ref="modal"
		class="settings-cinematic"
		:class="{ 'disable-advanced-rendering': !themeStore.advancedRendering }"
		max-width="72rem"
		width="min(72rem, calc(100vw - 3rem))"
	>
		<template #title>
			<div class="settings-title">
				<span class="settings-title-icon"><SettingsIcon /></span>
				<span
					><strong>{{ $t('blockera.localized.4f5aa7d14a18') }}</strong
					><small>{{ $t('blockera.localized.5f69605326e5') }}</small></span
				>
			</div>
		</template>

		<TabbedModal :tabs="tabs.filter((t) => !t.developerOnly || themeStore.devMode)">
			<template #footer>
				<div class="mt-auto text-secondary text-sm">
					<div
						v-if="saveLabel"
						class="settings-save-status"
						:class="`is-${saveState}`"
						aria-live="polite"
					>
						<span>{{ saveLabel }}</span>
						<button v-if="saveState === 'error'" type="button" @click="retrySave">
							{{ $t('blockera.ui.042c862e4467') }}
						</button>
						<small v-if="saveError">{{ saveError }}</small>
					</div>
					<div class="mb-3">
						<template v-if="progress > 0 && progress < 1">
							<p class="m-0 mb-2">
								{{ formatMessage(messages.downloading, { version: downloadingVersion }) }}
							</p>
							<ProgressBar :progress="progress" />
						</template>
					</div>
					<p v-if="themeStore.devMode" class="text-brand font-semibold m-0 mb-2">
						{{ formatMessage(developerModeEnabled) }}
					</p>
					<div class="flex items-center gap-3">
						<button
							v-tooltip="$t('blockera.localized.98322696f315')"
							class="p-0 m-0 bg-transparent border-none cursor-pointer button-animation"
							:aria-label="$t('blockera.localized.0108d8dcaa40')"
							:class="{
								'text-brand': themeStore.devMode,
								'text-secondary': !themeStore.devMode,
							}"
							@click="devModeCount"
						>
							<BlockEraLogo class="w-6 h-6" />
						</button>
						<div>
							<p class="m-0">BlockEra Launcher {{ version }}</p>
							<p class="m-0">
								<span v-if="osPlatform === 'macos'">macOS</span>
								<span v-else class="capitalize">{{ osPlatform }}</span>
								{{ osVersion }}
							</p>
						</div>
						<button
							v-if="updateState"
							type="button"
							class="w-8 h-8 cursor-pointer hover:brightness-75 neon-icon pulse border-none bg-transparent"
							:aria-label="$t('blockera.localized.c324fe2fb604')"
							@click="!installState && initUpdateModal()"
						>
							<template v-if="installState">
								<SpinnerIcon
									v-tooltip.bottom="$t('blockera.localized.04856d96c925')"
									class="size-6 animate-spin"
								/>
							</template>
							<template v-else>
								<DownloadIcon
									v-tooltip.bottom="$t('blockera.localized.c324fe2fb604')"
									class="size-6"
								/>
							</template>
						</button>
					</div>
				</div>
			</template>
		</TabbedModal>
		<!-- [AR] Feature -->
		<ModalWrapper
			ref="updateModalView"
			:has-to-type="false"
			:header="$t('blockera.localized.96fc0c3812ac')"
		>
			<div class="space-y-4 pb-12">
				<div class="space-y-2">
					<strong v-if="availableUpdate">{{
						$t('blockera.update.available-version', { version: availableUpdate.version })
					}}</strong>
					<strong v-else-if="checkingState">{{ $t('blockera.localized.2817459eb07e') }}</strong>
					<strong v-else>{{ $t('blockera.localized.5fc15792a3b6') }}</strong>
					<p v-if="availableUpdate?.body" class="text-secondary">{{ availableUpdate.body }}</p>
					<p v-else class="text-secondary">
						{{ $t('blockera.update.current-version', { version: version }) }}
					</p>
					<p v-if="updateError" class="update-request-error">{{ updateError }}</p>
				</div>
				<div class="absolute bottom-4 right-4 flex items-center gap-4 neon-button neon">
					<Button class="bordered" @click="closeUpdateModal">{{
						$t('blockera.ui.bbfa773e5a63')
					}}</Button>
					<Button
						v-if="availableUpdate"
						class="bordered"
						:disabled="installState"
						@click="initDownload()"
					>
						{{
							installState
								? $t('blockera.localized.8d27882331d1')
								: $t('blockera.localized.52c5be8aa0f2')
						}}
					</Button>
				</div>
			</div>
		</ModalWrapper>
	</ModalWrapper>
</template>

<style lang="scss" scoped>
@import '../../../../../../packages/assets/styles/neon-icon.scss';
@import '../../../../../../packages/assets/styles/neon-button.scss';
@import '../../../../../../packages/assets/styles/neon-text.scss';

code {
	background: linear-gradient(90deg, #005eff, #00cfff);
	background-clip: text;
	-webkit-background-clip: text;
	color: transparent;
}

.update-request-error {
	padding: 0.75rem;
	border: 1px solid rgba(255, 83, 123, 0.24);
	border-radius: 0.75rem;
	color: #ff9bb2;
	background: rgba(255, 70, 110, 0.08);
	white-space: pre-wrap;
	word-break: break-word;
}

.settings-title {
	display: flex;
	align-items: center;
	gap: 0.85rem;
	color: #fff;
}

.settings-title-icon {
	display: grid;
	place-items: center;
	width: 2.5rem;
	height: 2.5rem;
	border: 1px solid rgba(168, 85, 247, 0.38);
	border-radius: 0.75rem;
	color: #c084fc;
	background: rgba(126, 34, 206, 0.16);
}

.settings-title-icon :deep(svg) {
	width: 1.25rem;
	height: 1.25rem;
}
.settings-title > span:last-child {
	display: flex;
	flex-direction: column;
	gap: 0.2rem;
}
.settings-title strong {
	font-size: 1.05rem;
}
.settings-title small {
	color: rgba(226, 232, 240, 0.58);
	font-size: 0.76rem;
	font-weight: 500;
}

.settings-save-status {
	display: grid;
	grid-template-columns: max-content max-content;
	gap: 0.2rem 0.65rem;
	align-items: center;
	margin-bottom: 0.75rem;
	color: var(--blockera-text-secondary);
}

.settings-save-status.is-success {
	color: var(--blockera-success);
}
.settings-save-status.is-error {
	color: var(--blockera-danger);
}
.settings-save-status small {
	grid-column: 1 / -1;
}
.settings-save-status button {
	border: 1px solid currentColor;
	border-radius: var(--blockera-radius-sm);
	color: inherit;
	background: transparent;
	cursor: pointer;
}

:deep(.settings-cinematic .modal-overlay.standard) {
	background: rgba(2, 5, 11, 0.76);
	backdrop-filter: blur(14px);
}

:deep(.settings-cinematic .modal-body) {
	border: 1px solid rgba(255, 255, 255, 0.11);
	background:
		radial-gradient(circle at 14% 0%, rgba(126, 34, 206, 0.08), transparent 23rem), #101521 !important;
	box-shadow: 0 24px 70px rgba(0, 0, 0, 0.48) !important;
}

:deep(.settings-cinematic .modal-body > div:first-child) {
	border-color: rgba(255, 255, 255, 0.08) !important;
	background: rgba(5, 8, 15, 0.45);
}

:deep(.settings-cinematic .modal-body > div:nth-child(2)) {
	min-width: 0;
	overflow-x: hidden;
	padding: 1rem 1.25rem 1.25rem;
}

:deep(.settings-cinematic .tabbed-modal-layout) {
	width: min(62.5rem, calc(100vw - 8rem));
	min-width: 0;
	max-width: 100%;
}

:deep(.settings-cinematic .tabbed-modal-tabs) {
	min-width: 14.5rem;
}

:deep(.settings-cinematic .tabbed-modal-content) {
	width: 100%;
	min-width: 0;
	max-width: 100%;
	height: min(36rem, calc(100vh - 9rem));
	overflow-x: hidden;
	padding: 0.2rem 0.5rem 1.5rem 1.25rem;
	box-sizing: border-box;
}
:deep(.settings-cinematic .modal-body > div:nth-child(2) > div > div:first-child) {
	min-width: 14.5rem;
	padding: 0.35rem 0.9rem 0.35rem 0;
	border-color: rgba(255, 255, 255, 0.08) !important;
}

:deep(.settings-cinematic .modal-body > div:nth-child(2) > div > div:first-child button) {
	min-height: 2.65rem;
	border: 1px solid transparent;
	border-radius: 0.7rem;
	transition:
		transform 180ms cubic-bezier(0.22, 1, 0.36, 1),
		background-color 180ms cubic-bezier(0.22, 1, 0.36, 1),
		border-color 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

:deep(.settings-cinematic .modal-body > div:nth-child(2) > div > div:first-child button:hover) {
	transform: translateX(2px);
}

:deep(
	.settings-cinematic
		.modal-body
		> div:nth-child(2)
		> div
		> div:first-child
		button.bg-button-bgSelected
) {
	border-color: transparent;
	background: rgba(126, 34, 206, 0.1) !important;
	box-shadow: inset 3px 0 0 #a855f7;
	color: #e9d5ff !important;
}

:deep(
	.settings-cinematic .modal-body > div:nth-child(2) > div > div:last-child > div.overflow-y-auto
) {
	width: 100%;
	min-width: 0;
	max-width: 100%;
	height: min(36rem, calc(100vh - 12rem));
	padding: 0.2rem 0.5rem 1.5rem 1.25rem;
	box-sizing: border-box;
}

:deep(.launcher-settings-page) {
	display: flex;
	flex-direction: column;
	gap: 0.85rem;
	padding-right: 0.55rem;
}

:deep(.settings-page-header) {
	padding: 0.35rem 0 0.55rem;
}

:deep(.settings-page-header > p) {
	margin: 0 0 0.45rem;
	color: #c084fc;
	font-size: 0.68rem;
	font-weight: 800;
	letter-spacing: 0.14em;
}

:deep(.settings-page-header h2) {
	margin: 0;
	color: #fff;
	font-size: 1.55rem;
	line-height: 1.1;
}

:deep(.settings-page-header > span) {
	display: block;
	margin-top: 0.45rem;
	color: rgba(226, 232, 240, 0.62);
	font-size: 0.88rem;
}

:deep(.settings-section) {
	padding: 1rem 0.5rem;
	border-top: 1px solid rgba(255, 255, 255, 0.12);
	background: transparent;
}

:deep(.settings-section-heading) {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 1rem;
	margin-bottom: 0.85rem;
}

:deep(.settings-section h3),
:deep(.settings-row h3) {
	margin: 0;
	color: #f8fafc;
	font-size: 0.92rem;
	font-weight: 750;
}

:deep(.settings-section p),
:deep(.settings-row p) {
	margin: 0.25rem 0 0;
	color: rgba(203, 213, 225, 0.58);
	font-size: 0.78rem;
	line-height: 1.35;
}

:deep(.settings-section-heading > strong) {
	min-width: 4rem;
	padding: 0.45rem 0.7rem;
	color: #d8b4fe;
	background: transparent;
	text-align: center;
}

:deep(.settings-list) {
	padding-block: 0.3rem;
}
:deep(.settings-row) {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 1.5rem;
	min-height: 3.45rem;
	padding: 0.75rem 0.7rem;
	border-bottom: 1px solid rgba(255, 255, 255, 0.06);
}

:deep(.settings-row:last-child) {
	border-bottom: 0;
}
:deep(.settings-row > div:first-child) {
	min-width: 0;
}

:deep(.settings-resolution) {
	display: grid;
	grid-template-columns: 1fr 1fr;
	gap: 0.7rem;
	padding: 0.4rem 0.7rem 0.7rem;
}

:deep(.settings-fields) {
	display: grid;
	gap: 0.75rem;
}
:deep(.settings-fields label),
:deep(.settings-resolution label) {
	display: grid;
	gap: 0.38rem;
	color: rgba(226, 232, 240, 0.72);
	font-size: 0.75rem;
	font-weight: 650;
}
:deep(.settings-fields input),
:deep(.settings-resolution input) {
	width: 100%;
	box-sizing: border-box;
	background: rgba(5, 8, 15, 0.68);
	border-color: rgba(255, 255, 255, 0.09);
}

:deep(.java-stack) {
	padding: 0.35rem;
}
:deep(.java-version-row) {
	display: grid;
	grid-template-columns: minmax(8.5rem, 10rem) minmax(0, 1fr);
	align-items: center;
	min-width: 0;
	gap: 1rem;
	padding: 0.8rem;
	border-bottom: 1px solid rgba(255, 255, 255, 0.06);
}

:deep(.java-version-row:last-child) {
	border-bottom: 0;
}
:deep(.java-version-row > div:first-child) {
	display: flex;
	min-width: 0;
	flex-direction: column;
	gap: 0.25rem;
}

:deep(.java-version-row > .toggle-setting) {
	min-width: 0;
	max-width: 100%;
}
:deep(.java-version-row strong) {
	color: #fff;
	font-size: 0.9rem;
}
:deep(.java-version-row span) {
	color: rgba(203, 213, 225, 0.52);
	font-size: 0.72rem;
}

@media (prefers-reduced-motion: no-preference) {
	:deep(.launcher-settings-page) {
		animation: settings-page-enter 350ms cubic-bezier(0.22, 1, 0.36, 1) both;
	}
}

@keyframes settings-page-enter {
	from {
		opacity: 0;
		transform: translateY(6px);
	}
	to {
		opacity: 1;
		transform: translateY(0);
	}
}

@media (prefers-reduced-motion: reduce) {
	:deep(.settings-cinematic *) {
		transition: none !important;
	}
}
</style>
