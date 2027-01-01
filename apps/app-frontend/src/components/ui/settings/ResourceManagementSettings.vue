<script setup>
import { launcherMessage } from '@/helpers/launcher-language'
import { BoxIcon, FolderSearchIcon, TrashIcon } from '@modrinth/assets'
import { Button, injectNotificationManager, Slider } from '@modrinth/ui'
import { open } from '@tauri-apps/plugin-dialog'
import { ref, watch } from 'vue'

import ConfirmModalWrapper from '@/components/ui/modal/ConfirmModalWrapper.vue'
import StorageUsagePanel from '@/components/ui/settings/StorageUsagePanel.vue'
import { useAppSettings } from '@/composables/use-app-settings'
import { purge_cache_types } from '@/helpers/cache.js'

const { handleError } = injectNotificationManager()
const { settings, saveKey } = await useAppSettings()
const pendingDirectory = ref(settings.value.custom_dir ?? '')
const directoryError = ref('')

watch(
	() => settings.value.max_concurrent_downloads,
	(value) => void saveKey('max_concurrent_downloads', value, 250),
)
watch(
	() => settings.value.max_concurrent_writes,
	(value) => void saveKey('max_concurrent_writes', value, 250),
)

async function purgeCache() {
	await purge_cache_types([
		'project',
		'version',
		'user',
		'team',
		'organization',
		'loader_manifest',
		'minecraft_manifest',
		'categories',
		'report_types',
		'loaders',
		'game_versions',
		'donation_platforms',
		'file_update',
		'search_results',
	]).catch(handleError)
}

async function findLauncherDir() {
	const newDir = await open({
		multiple: false,
		directory: true,
		title: launcherMessage('blockera.dynamic.0acf9ba20998'),
	})

	if (newDir) {
		pendingDirectory.value = newDir.path ?? newDir
		directoryError.value = ''
	}
}

async function applyLauncherDir() {
	const directory = pendingDirectory.value.trim()
	if (!directory) {
		directoryError.value = launcherMessage('blockera.dynamic.9a6b2e3350fd')
		return
	}
	directoryError.value = ''
	try {
		await saveKey('custom_dir', directory)
	} catch (error) {
		directoryError.value = error instanceof Error ? error.message : String(error)
	}
}
</script>

<template>
	<div class="launcher-settings-page">
		<header class="settings-page-header">
			<p>{{ $t('blockera.localized.ru.b2b26ada5a8e') }}</p>
			<h2>{{ $t('blockera.ui.ed98902aa712') }}</h2>
			<span>{{ $t('blockera.localized.ru.2d6c13741d5f') }}</span>
		</header>
		<section class="settings-section settings-fields">
			<div class="settings-section-heading">
				<div>
					<h3>{{ $t('blockera.localized.ru.eb9aa30d161f') }}</h3>
					<p>
						{{ $t('blockera.localized.ru.bbc05a3586db') }}
					</p>
				</div>
			</div>
			<div class="directory-field">
				<div class="iconified-input w-full directory-path">
					<BoxIcon />
					<input id="appDir" v-model="pendingDirectory" type="text" class="input" readonly />
					<Button
						v-tooltip="$t('blockera.localized.20e97c984450')"
						class="r-btn"
						:aria-label="$t('blockera.localized.20e97c984450')"
						@click="findLauncherDir"
					>
						<FolderSearchIcon />
					</Button>
				</div>
				<p v-if="directoryError" class="text-red" role="alert">{{ directoryError }}</p>
				<Button
					class="directory-apply"
					:disabled="pendingDirectory === (settings.custom_dir ?? '')"
					@click="applyLauncherDir"
					>{{ $t('blockera.localized.ru.e793d7d895c5') }}</Button
				>
			</div>
		</section>

		<StorageUsagePanel />

		<section class="settings-section settings-list">
			<ConfirmModalWrapper
				ref="purgeCacheConfirmModal"
				:title="$t('blockera.localized.ru.88309a1f3614')"
				:description="$t('blockera.localized.ru.ee147a207e54')"
				:has-to-type="false"
				:proceed-label="$t('blockera.dynamic.e98d5f891353')"
				:show-ad-on-close="false"
				@proceed="purgeCache"
			/>

			<div class="settings-row">
				<div>
					<h3>{{ $t('blockera.localized.ru.0ac92c361878') }}</h3>
					<p>{{ $t('blockera.localized.ru.10861680f99f') }}</p>
				</div>
				<button id="purge-cache" class="btn min-w-max" @click="$refs.purgeCacheConfirmModal.show()">
					<TrashIcon /> {{ $t('blockera.localized.ru.98b2073ed181') }}
				</button>
			</div>
		</section>

		<section class="settings-section">
			<div class="settings-section-heading">
				<div>
					<h3>{{ $t('blockera.localized.ru.8a65f0c3467c') }}</h3>
					<p>{{ $t('blockera.localized.ru.4a3fa3c2750f') }}</p>
				</div>
				<strong>{{ settings.max_concurrent_downloads }}</strong>
			</div>
			<Slider
				id="max-downloads"
				v-model="settings.max_concurrent_downloads"
				:min="1"
				:max="10"
				:step="1"
			/>
		</section>
		<section class="settings-section">
			<div class="settings-section-heading">
				<div>
					<h3>{{ $t('blockera.localized.ru.d4ea7cc1db62') }}</h3>
					<p>{{ $t('blockera.localized.ru.0b4e2c1674bc') }}</p>
				</div>
				<strong>{{ settings.max_concurrent_writes }}</strong>
			</div>
			<Slider
				id="max-writes"
				v-model="settings.max_concurrent_writes"
				:min="1"
				:max="50"
				:step="1"
			/>
		</section>
	</div>
</template>

<style scoped>
.directory-field {
	display: flex;
	flex-direction: column;
	align-items: flex-start;
	gap: 0.75rem;
	min-width: 0;
}
.directory-path {
	min-width: 0;
	box-sizing: border-box;
}
.directory-path input {
	min-width: 0;
	padding-right: 3rem;
}
.directory-apply {
	max-width: 100%;
}
</style>
