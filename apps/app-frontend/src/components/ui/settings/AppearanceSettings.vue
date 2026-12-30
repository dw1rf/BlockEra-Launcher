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
			<p>ВНЕШНИЙ ВИД</p>
			<h2>Интерфейс лаунчера</h2>
			<span>Настройте оформление, поведение окна и стартовый экран.</span>
		</header>

		<section class="settings-section">
			<div class="settings-section-heading">
				<div>
					<h3>Фирменная тема BlockEra</h3>
					<p>Тёмное фиолетовое оформление оптимизировано для всех экранов лаунчера.</p>
				</div>
			</div>
			<div class="settings-row">
				<div>
					<h3>BlockEra Dark</h3>
					<p>Единая контрастная тема без светлых и системных конфликтов.</p>
				</div>
				<span class="theme-active-badge">Активна</span>
			</div>
		</section>

		<section class="settings-section settings-list">
			<div class="settings-row">
				<div>
					<h3>Масштаб интерфейса</h3>
					<p>⌘/Ctrl + плюс или минус, ⌘/Ctrl + 0 для сброса.</p>
				</div>
				<div class="ui-zoom-control" aria-label="Масштаб интерфейса">
					<button
						type="button"
						aria-label="Уменьшить масштаб"
						:disabled="uiZoom <= MIN_UI_ZOOM"
						@click="changeUiZoom(uiZoom - 10)"
					>
						−
					</button>
					<output>{{ uiZoom }}%</output>
					<button
						type="button"
						aria-label="Увеличить масштаб"
						:disabled="uiZoom >= MAX_UI_ZOOM"
						@click="changeUiZoom(uiZoom + 10)"
					>
						+
					</button>
				</div>
			</div>
			<div class="settings-row">
				<div>
					<h3>Эффекты интерфейса</h3>
					<p>Размытие, прозрачность и плавные переходы. Отключите на слабых видеокартах.</p>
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
					<h3>Скрывать ник в примерочной</h3>
					<p>Не показывать подпись над персонажем на странице скинов.</p>
				</div>
				<Toggle id="hide-nametag-skins-page" v-model="settings.hide_nametag_skins_page" />
			</div>

			<div v-if="os !== 'MacOS'" class="settings-row">
				<div>
					<h3>Системная рамка окна</h3>
					<p>Использовать стандартное оформление Windows. Потребуется перезапуск.</p>
				</div>
				<Toggle id="native-decorations" v-model="settings.native_decorations" />
			</div>

			<div class="settings-row">
				<div>
					<h3>Сворачивать при запуске</h3>
					<p>Автоматически скрывать лаунчер после запуска Minecraft.</p>
				</div>
				<Toggle id="minimize-launcher" v-model="settings.hide_on_process_start" />
			</div>
		</section>

		<section class="settings-section settings-list">
			<div class="settings-row">
				<div>
					<h3>Стартовая вкладка</h3>
					<p>Экран, который открывается сразу после запуска BlockEra Launcher.</p>
				</div>
				<Combobox
					id="opening-page"
					v-model="settings.default_page"
					name="Opening page dropdown"
					class="w-40"
					:options="[
						{ value: 'home', label: 'Главная' },
						{ value: 'library', label: 'Библиотека' },
					]"
					:display-value="settings.default_page === 'library' ? 'Библиотека' : 'Главная'"
				/>
			</div>

			<div class="settings-row">
				<div>
					<h3>Недавние миры на главной</h3>
					<p>Показывать быстрый переход к недавно запущенным мирам.</p>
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
					<h3>Сворачиваемая боковая панель</h3>
					<p>Разрешить скрывать боковую панель на детальных страницах.</p>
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
