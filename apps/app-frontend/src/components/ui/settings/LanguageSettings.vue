<script setup lang="ts">
import { injectNotificationManager, LOCALES } from '@modrinth/ui'
import { ref } from 'vue'

import { useAppSettings } from '@/composables/use-app-settings'
import { launcherText } from '@/helpers/launcher-language'
import i18n from '@/i18n.config'

const { settings, saveKey } = await useAppSettings()
const { handleError } = injectNotificationManager()
const changing = ref(false)
async function changeLanguage(event: Event) {
	const locale = (event.target as HTMLSelectElement).value
	if (!LOCALES.some((item) => item.code === locale)) return
	const previous = settings.value.locale
	changing.value = true
	try {
		await saveKey('locale', locale)
		i18n.global.locale.value = locale
		document.documentElement.lang = locale
	} catch (error) {
		settings.value.locale = previous
		handleError(error as Error)
	} finally {
		changing.value = false
	}
}
</script>
<template>
	<div class="launcher-settings-page">
		<header class="settings-page-header">
			<h2>{{ launcherText('Interface language') }}</h2>
			<span>{{ launcherText('Choose a language for menus, notifications and dialogs.') }}</span>
		</header>
		<section class="settings-section">
			<label for="launcher-language">{{ launcherText('Language') }}</label>
			<select
				id="launcher-language"
				:value="settings.locale"
				:disabled="changing"
				@change="changeLanguage"
			>
				<option v-for="locale in LOCALES" :key="locale.code" :value="locale.code">
					{{ locale.name }}
				</option>
			</select>
			<p role="status">
				{{
					launcherText(
						changing
							? 'Saving...'
							: 'Your choice is saved automatically. Some community translations may be incomplete.',
					)
				}}
			</p>
		</section>
	</div>
</template>
<style scoped>
select {
	display: block;
	width: min(100%, 28rem);
	min-height: 2.75rem;
	margin-top: 0.5rem;
	padding: 0.55rem 0.8rem;
	font: inherit;
	color: var(--blockera-text);
	color-scheme: dark;
	background: var(--blockera-surface-raised);
	border: 1px solid var(--blockera-glass-border);
	border-radius: var(--blockera-radius-md);
}
select option {
	color: var(--blockera-text);
	background: var(--blockera-surface-raised);
}
select:focus-visible {
	outline: 2px solid var(--blockera-focus);
	outline-offset: 2px;
}
select + p {
	margin: 0.65rem 0 0;
	line-height: 1.45;
}
</style>
