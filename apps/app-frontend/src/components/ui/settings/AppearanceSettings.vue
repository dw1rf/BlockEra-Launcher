<script setup lang="ts">
import { Combobox, Toggle } from '@modrinth/ui'
import { onMounted, onUnmounted, ref, watch } from 'vue'

import { useAppSettings } from '@/composables/use-app-settings'
import { getUiZoom, MAX_UI_ZOOM, MIN_UI_ZOOM, setUiZoom, UI_ZOOM_CHANGED } from '@/helpers/ui-zoom'
import { getOS } from '@/helpers/utils'
import { useTheming } from '@/store/state'

const themeStore = useTheming()

const os = ref(await getOS())
const { settings, saveKey } = await useAppSettings()
const uiZoom = ref(getUiZoom())
const syncUiZoom = (event: Event) => {
	uiZoom.value = (event as CustomEvent<number>).detail
}
onMounted(() => window.addEventListener(UI_ZOOM_CHANGED, syncUiZoom))
onUnmounted(() => window.removeEventListener(UI_ZOOM_CHANGED, syncUiZoom))
const changeUiZoom = (value: number) =>
	void setUiZoom(value).catch((error) =>
		console.warn('Не удалось изменить масштаб интерфейса.', error),
	)
settings.value.theme = 'dark'
themeStore.setThemeState('dark')

watch(
	() => settings.value.advanced_rendering,
	(value) => void saveKey('advanced_rendering', value),
)
watch(
	() => settings.value.hide_nametag_skins_page,
	(value) => void saveKey('hide_nametag_skins_page', value),
)
watch(
	() => settings.value.native_decorations,
	(value) => void saveKey('native_decorations', value),
)
watch(
	() => settings.value.hide_on_process_start,
	(value) => void saveKey('hide_on_process_start', value),
)
watch(
	() => settings.value.default_page,
	(value) => void saveKey('default_page', value),
)
watch(
	() => settings.value.toggle_sidebar,
	(value) => void saveKey('toggle_sidebar', value),
)
watch(
	() => settings.value.feature_flags.worlds_in_home,
	() => void saveKey('feature_flags', { ...settings.value.feature_flags }),
)
</script>
<template>
	<div class="launcher-settings-page">
		<header class="settings-page-header">
			<p>{{ $t('blockera.localized.13636008cc19') }}</p>
			<h2>{{ $t('blockera.localized.0ee27ccaaf72') }}</h2>
			<span>{{ $t('blockera.localized.b5be1781c8d6') }}</span>
		</header>

		<section class="settings-section">
			<div class="settings-section-heading">
				<div>
					<h3>{{ $t('blockera.localized.8c694b162815') }}</h3>
					<p>{{ $t('blockera.localized.805406bc5e49') }}</p>
				</div>
			</div>
			<div class="settings-row">
				<div>
					<h3>BlockEra Dark</h3>
					<p>{{ $t('blockera.localized.0c3d0067b407') }}</p>
				</div>
				<span class="theme-active-badge">{{ $t('blockera.localized.a733b809d2f1') }}</span>
			</div>
		</section>

		<section class="settings-section settings-list">
			<div class="settings-row">
				<div>
					<h3>{{ $t('blockera.localized.0e06dc45b037') }}</h3>
					<p>{{ $t('blockera.localized.e0a160cd1ba8') }}</p>
				</div>
				<div class="ui-zoom-control" :aria-label="$t('blockera.localized.0e06dc45b037')">
					<button
						type="button"
						:aria-label="$t('blockera.localized.a4ae4b24a1f5')"
						:disabled="uiZoom <= MIN_UI_ZOOM"
						@click="changeUiZoom(uiZoom - 10)"
					>
						−
					</button>
					<output>{{ uiZoom }}%</output>
					<button
						type="button"
						:aria-label="$t('blockera.localized.4fc05f2763ba')"
						:disabled="uiZoom >= MAX_UI_ZOOM"
						@click="changeUiZoom(uiZoom + 10)"
					>
						+
					</button>
				</div>
			</div>
			<div class="settings-row">
				<div>
					<h3>{{ $t('blockera.localized.d45f948ef1c5') }}</h3>
					<p>{{ $t('blockera.localized.f4bfccda3372') }}</p>
				</div>

				<Toggle
					id="advanced-rendering"
					:model-value="themeStore.advancedRendering"
					@update:model-value="
						(e) => {
							themeStore.advancedRendering = !!e
							settings.advanced_rendering = themeStore.advancedRendering
						}
					"
				/>
			</div>

			<div class="settings-row">
				<div>
					<h3>{{ $t('blockera.localized.a81df388ab15') }}</h3>
					<p>{{ $t('blockera.localized.861f84f273f3') }}</p>
				</div>
				<Toggle id="hide-nametag-skins-page" v-model="settings.hide_nametag_skins_page" />
			</div>

			<div v-if="os !== 'MacOS'" class="settings-row">
				<div>
					<h3>{{ $t('blockera.localized.658bf9d2fe17') }}</h3>
					<p>{{ $t('blockera.localized.bb987651b86e') }}</p>
				</div>
				<Toggle id="native-decorations" v-model="settings.native_decorations" />
			</div>

			<div class="settings-row">
				<div>
					<h3>{{ $t('blockera.localized.024d906ba59c') }}</h3>
					<p>{{ $t('blockera.localized.571e50ae4a61') }}</p>
				</div>
				<Toggle id="minimize-launcher" v-model="settings.hide_on_process_start" />
			</div>
		</section>

		<section class="settings-section settings-list">
			<div class="settings-row">
				<div>
					<h3>{{ $t('blockera.localized.35e9ccdc89cb') }}</h3>
					<p>{{ $t('blockera.localized.936825cd5530') }}</p>
				</div>
				<Combobox
					id="opening-page"
					v-model="settings.default_page"
					name="Opening page dropdown"
					class="w-40"
					:options="[
						{ value: 'home', label: $t('blockera.ui.70f8bb9a8a53') },
						{ value: 'library', label: $t('blockera.ui.b8100f5ba8bd') },
					]"
					:display-value="
						settings.default_page === 'library'
							? $t('blockera.ui.b8100f5ba8bd')
							: $t('blockera.ui.70f8bb9a8a53')
					"
				/>
			</div>

			<div class="settings-row">
				<div>
					<h3>{{ $t('blockera.localized.1f027852f4b0') }}</h3>
					<p>{{ $t('blockera.localized.2fa0dfb9d7aa') }}</p>
				</div>
				<Toggle
					:model-value="themeStore.getFeatureFlag('worlds_in_home')"
					@update:model-value="
						() => {
							const newValue = !themeStore.getFeatureFlag('worlds_in_home')
							themeStore.featureFlags['worlds_in_home'] = newValue
							settings.feature_flags['worlds_in_home'] = newValue
						}
					"
				/>
			</div>

			<div class="settings-row">
				<div>
					<h3>{{ $t('blockera.localized.81e7ac36460f') }}</h3>
					<p>{{ $t('blockera.localized.e591ecc29339') }}</p>
				</div>
				<Toggle
					id="toggle-sidebar"
					:model-value="settings.toggle_sidebar"
					@update:model-value="
						(e) => {
							settings.toggle_sidebar = !!e
							themeStore.toggleSidebar = settings.toggle_sidebar
						}
					"
				/>
			</div>
		</section>
	</div>
</template>

<style scoped>
.ui-zoom-control {
	display: flex;
	align-items: center;
	gap: 0.5rem;
	flex: 0 0 auto;
}
.ui-zoom-control button {
	width: 2.5rem;
	height: 2.5rem;
	border: 1px solid rgba(216, 180, 254, 0.35);
	border-radius: 0.5rem;
	background: rgba(91, 33, 182, 0.25);
	color: #f3e8ff;
	font: inherit;
	cursor: pointer;
}
.ui-zoom-control button:disabled {
	opacity: 0.45;
	cursor: default;
}
.ui-zoom-control button:focus-visible {
	outline: 2px solid #d8b4fe;
	outline-offset: 2px;
}
.ui-zoom-control output {
	min-width: 3.2rem;
	color: #f8fafc;
	text-align: center;
}
.theme-active-badge {
	padding: 0.45rem 0.75rem;
	border-left: 2px solid #c084fc;
	background: transparent;
	color: #d8b4fe;
	font-weight: 700;
}
</style>
