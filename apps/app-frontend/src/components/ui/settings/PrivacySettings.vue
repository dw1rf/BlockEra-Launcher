<script setup lang="ts">
import { Toggle } from '@modrinth/ui'
import { watch } from 'vue'

import { useAppSettings } from '@/composables/use-app-settings'

const { settings, saveKey } = await useAppSettings()

watch(
	() => settings.value.discord_rpc,
	(value) => void saveKey('discord_rpc', value),
)
</script>

<template>
	<div class="launcher-settings-page">
		<header class="settings-page-header">
			<p>{{ $t('blockera.localized.ru.bc1fa27b0c3b') }}</p>
			<h2>{{ $t('blockera.localized.ru.4dd0afc81bab') }}</h2>
			<span>{{ $t('blockera.localized.ru.854f1beee13a') }}</span>
		</header>
		<section class="settings-section settings-list">
			<div class="settings-row">
				<div>
					<h3>{{ $t('blockera.localized.ru.2b222cf61e78') }}</h3>
					<p>{{ $t('blockera.localized.ru.98c597f472e0') }}</p>
				</div>
				<strong>{{ $t('blockera.localized.ru.50410ff26702') }}</strong>
			</div>
			<div class="settings-row">
				<div>
					<h3>{{ $t('blockera.localized.ru.1b00018a5d95') }}</h3>
					<p>{{ $t('blockera.localized.ru.48828ab6b063') }}</p>
				</div>
				<strong>{{ $t('blockera.localized.ru.50410ff26702') }}</strong>
			</div>
			<div class="settings-row">
				<div>
					<h3>{{ $t('blockera.localized.ru.3a65c7dd26a8') }}</h3>
					<p>
						{{ $t('blockera.localized.ru.9e79628928e4') }}
					</p>
				</div>
				<Toggle id="disable-discord-rpc" v-model="settings.discord_rpc" />
			</div>
		</section>
	</div>
</template>
