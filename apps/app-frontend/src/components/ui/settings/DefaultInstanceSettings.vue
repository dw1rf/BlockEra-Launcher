<script setup lang="ts">
import { injectNotificationManager, Slider, Toggle } from '@modrinth/ui'
import { ref, watch } from 'vue'

import { useAppSettings } from '@/composables/use-app-settings'
import useMemorySlider from '@/composables/useMemorySlider'

const { handleError } = injectNotificationManager()

const { settings, saveKey } = await useAppSettings()
const launchArgs = ref(settings.value.extra_launch_args.join(' '))
const envVars = ref(settings.value.custom_env_vars.map((x) => x.join('=')).join(' '))

const { maxMemory, snapPoints } = (await useMemorySlider().catch(handleError)) as unknown as {
	maxMemory: number
	snapPoints: number[]
}

watch(
	() => settings.value.force_fullscreen,
	(value) => void saveKey('force_fullscreen', value),
)
watch(
	[() => settings.value.game_resolution[0], () => settings.value.game_resolution[1]],
	() => void saveKey('game_resolution', [...settings.value.game_resolution], 250),
)
watch(
	() => settings.value.memory.maximum,
	() => void saveKey('memory', { ...settings.value.memory }, 250),
)
watch(launchArgs, (value) => {
	void saveKey('extra_launch_args', value.trim().split(/\s+/).filter(Boolean), 250)
})
watch(envVars, (value) => {
	const parsed = value
		.trim()
		.split(/\s+/)
		.filter(Boolean)
		.map((entry) => {
			const separator = entry.indexOf('=')
			return separator > 0 ? [entry.slice(0, separator), entry.slice(separator + 1)] : null
		})
		.filter((entry): entry is [string, string] => !!entry)
	void saveKey('custom_env_vars', parsed, 250)
})
watch(
	[
		() => settings.value.hooks.pre_launch || undefined,
		() => settings.value.hooks.wrapper || undefined,
		() => settings.value.hooks.post_exit || undefined,
	],
	() =>
		void saveKey(
			'hooks',
			{
				...settings.value.hooks,
				pre_launch: settings.value.hooks.pre_launch || undefined,
				wrapper: settings.value.hooks.wrapper || undefined,
				post_exit: settings.value.hooks.post_exit || undefined,
			},
			250,
		),
)
</script>

<template>
	<div class="launcher-settings-page">
		<header class="settings-page-header">
			<p>{{ $t('blockera.localized.ru.ebcad44514ac') }}</p>
			<h2>{{ $t('blockera.localized.ru.aa76d6f58121') }}</h2>
			<span>{{ $t('blockera.localized.ru.6247393db07d') }}</span>
		</header>

		<section class="settings-section settings-list">
			<div class="settings-section-heading">
				<div>
					<h3>{{ $t('blockera.localized.ru.b4130e6abd98') }}</h3>
					<p>{{ $t('blockera.localized.ru.8886bedde752') }}</p>
				</div>
			</div>
			<div class="settings-row">
				<div>
					<h3>{{ $t('instance.settings.tabs.window.fullscreen') }}</h3>
					<p>{{ $t('blockera.localized.ru.046d65652a65') }}</p>
				</div>
				<Toggle id="fullscreen" v-model="settings.force_fullscreen" />
			</div>
			<div class="settings-resolution">
				<label
					><span>{{ $t('instance.settings.tabs.window.width') }}</span
					><input
						id="width"
						v-model.number="settings.game_resolution[0]"
						:disabled="settings.force_fullscreen"
						autocomplete="off"
						type="number"
						placeholder="1920"
				/></label>
				<label
					><span>{{ $t('instance.settings.tabs.window.height') }}</span
					><input
						id="height"
						v-model.number="settings.game_resolution[1]"
						:disabled="settings.force_fullscreen"
						autocomplete="off"
						type="number"
						placeholder="1080"
				/></label>
			</div>
		</section>

		<section class="settings-section">
			<div class="settings-section-heading">
				<div>
					<h3>{{ $t('blockera.localized.ru.5b8b7248908b') }}</h3>
					<p>{{ $t('blockera.localized.ru.2c4d0af7fa51') }}</p>
				</div>
				<strong>{{ settings.memory.maximum }} MB</strong>
			</div>
			<Slider
				id="max-memory"
				v-model="settings.memory.maximum"
				:min="512"
				:max="maxMemory"
				:step="64"
				:snap-points="snapPoints"
				:snap-range="512"
				unit="MB"
			/>
		</section>

		<section class="settings-section settings-fields">
			<div class="settings-section-heading">
				<div>
					<h3>{{ $t('blockera.localized.ru.2ce7dd334dc2') }}</h3>
					<p>{{ $t('blockera.localized.ru.501cf5fe4170') }}</p>
				</div>
			</div>
			<label
				><span>{{ $t('instance.settings.tabs.java.java-arguments') }}</span
				><input
					id="java-args"
					v-model="launchArgs"
					autocomplete="off"
					type="text"
					:placeholder="$t('blockera.localized.ru.66a472cc3f56')"
			/></label>
			<label
				><span>{{ $t('blockera.localized.ru.858794aaacd7') }}</span
				><input
					id="env-vars"
					v-model="envVars"
					autocomplete="off"
					type="text"
					placeholder="Например: NAME=value"
			/></label>
		</section>

		<section class="settings-section settings-fields">
			<div class="settings-section-heading">
				<div>
					<h3>{{ $t('instance.settings.tabs.hooks') }}</h3>
					<p>{{ $t('blockera.localized.ru.fb8928175e7e') }}</p>
				</div>
			</div>
			<label
				><span>{{ $t('instance.settings.tabs.hooks.pre-launch') }}</span
				><input
					id="pre-launch"
					v-model="settings.hooks.pre_launch"
					autocomplete="off"
					type="text"
					:placeholder="$t('blockera.localized.ru.03722da2ccca')"
			/></label>
			<label
				><span>{{ $t('instance.settings.tabs.hooks.wrapper') }}</span
				><input
					id="wrapper"
					v-model="settings.hooks.wrapper"
					autocomplete="off"
					type="text"
					:placeholder="$t('blockera.localized.ru.ffaa74ac61d9')"
			/></label>
			<label
				><span>{{ $t('blockera.localized.ru.f451d8bea034') }}</span
				><input
					id="post-exit"
					v-model="settings.hooks.post_exit"
					autocomplete="off"
					type="text"
					:placeholder="$t('blockera.localized.ru.c7dd8e8604cd')"
			/></label>
		</section>
	</div>
</template>
