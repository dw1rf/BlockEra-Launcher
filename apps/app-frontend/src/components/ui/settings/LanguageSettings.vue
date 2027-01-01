<script setup lang="ts">
import { Combobox, injectNotificationManager, LOCALES } from '@modrinth/ui'
import { ref } from 'vue'

import { useAppSettings } from '@/composables/use-app-settings'
import { launcherText } from '@/helpers/launcher-language'
import i18n from '@/i18n.config'

const { settings, saveKey } = await useAppSettings()
const { handleError } = injectNotificationManager()
const changing = ref(false)
async function changeLanguage(locale: string) {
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
			<Combobox
				id="launcher-language"
				:model-value="settings.locale"
				:options="LOCALES.map((locale) => ({ value: locale.code, label: locale.name }))"
				:display-value="LOCALES.find((locale) => locale.code === settings.locale)?.name"
				:name="launcherText('Language')"
				class="language-select"
				:disabled="changing"
				@update:model-value="changeLanguage"
			/>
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
.language-select {
	display: block;
	width: min(100%, 28rem);
	margin-top: 0.5rem;
}
.language-select + p {
	margin: 0.65rem 0 0;
	line-height: 1.45;
}
</style>
