<template>
	<div class="running-app-bar" :class="{ compact: props.compact }">
		<div class="action-groups">
			<div v-if="!props.compact && offline" class="status">
				<UnplugIcon />
				<div class="running-text">
					<span> {{ $t('blockera.ui.e01fa717bacc') }} </span>
				</div>
			</div>
			<div v-if="!props.compact && selectedProcess" class="status">
				<span class="circle running" />
				<div ref="profileButton" class="running-text">
					<router-link
						class="text-primary"
						:to="`/instance/${encodeURIComponent(selectedProcess.profile.path)}`"
					>
						{{ selectedProcess.profile.name }}
					</router-link>
					<div
						v-if="currentProcesses.length > 1"
						class="arrow button-base"
						:class="{ rotate: showProfiles }"
						@click="toggleProfiles()"
					>
						<DropdownIcon />
					</div>
				</div>
				<Button
					v-tooltip="$t('blockera.ui.f4cb180ae6e3')"
					icon-only
					class="icon-button stop"
					@click="stop(selectedProcess)"
				>
					<StopCircleIcon />
				</Button>
				<Button
					v-tooltip="$t('blockera.ui.4c3958dd9176')"
					icon-only
					class="icon-button"
					@click="goToTerminal()"
				>
					<TerminalSquareIcon />
				</Button>
			</div>
			<div v-else-if="!props.compact" class="status">
				<span class="circle stopped" />
				<span class="running-text"> {{ $t('blockera.ui.8f44dc9b8e8b') }} </span>
			</div>
		</div>
		<transition name="download">
			<Card
				v-if="showProfiles === true && currentProcesses.length > 0"
				ref="profiles"
				class="profile-card"
			>
				<Button
					v-for="process in currentProcesses"
					:key="process.uuid"
					class="profile-button"
					@click="selectProcess(process)"
				>
					<div class="text"><span class="circle running" /> {{ process.profile.name }}</div>
					<Button
						v-tooltip="$t('blockera.ui.f4cb180ae6e3')"
						icon-only
						class="icon-button stop"
						@click.stop="stop(process)"
					>
						<StopCircleIcon />
					</Button>
					<Button
						v-tooltip="$t('blockera.ui.4c3958dd9176')"
						icon-only
						class="icon-button"
						@click.stop="goToTerminal(process.profile.path)"
					>
						<TerminalSquareIcon />
					</Button>
				</Button>
			</Card>
		</transition>
	</div>
</template>

<script setup>
import { DropdownIcon, StopCircleIcon, TerminalSquareIcon, UnplugIcon } from '@modrinth/assets'
import { Button, Card, injectNotificationManager } from '@modrinth/ui'
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'

import { trackEvent } from '@/helpers/analytics'
import { process_listener } from '@/helpers/events'
import { get_all as getRunningProcesses, kill as killProcess } from '@/helpers/process'
import { get_many } from '@/helpers/profile.js'

const { handleError } = injectNotificationManager()
const props = defineProps({
	compact: {
		type: Boolean,
		default: false,
	},
})

const router = useRouter()
const profiles = ref(null)
const profileButton = ref(null)

const showProfiles = ref(false)

const currentProcesses = ref([])
const selectedProcess = ref()

const refresh = async () => {
	const processes = await getRunningProcesses().catch(handleError)
	const profiles = await get_many(processes.map((x) => x.profile_path)).catch(handleError)

	currentProcesses.value = processes.map((x) => ({
		profile: profiles.find((prof) => x.profile_path === prof.path),
		...x,
	}))
	if (!selectedProcess.value || !currentProcesses.value.includes(selectedProcess.value)) {
		selectedProcess.value = currentProcesses.value[0]
	}
}

await refresh()

const offline = ref(!navigator.onLine)
window.addEventListener('offline', () => {
	offline.value = true
})
window.addEventListener('online', () => {
	offline.value = false
})

const unlistenProcess = await process_listener(async () => {
	await refresh()
})

const stop = async (process) => {
	try {
		await killProcess(process.uuid).catch(handleError)

		trackEvent('InstanceStop', {
			loader: process.profile.loader,
			game_version: process.profile.game_version,
			source: 'AppBar',
		})
	} catch (e) {
		console.error(e)
	}
	await refresh()
}

const goToTerminal = (path) => {
	router.push(`/instance/${encodeURIComponent(path ?? selectedProcess.value.profile.path)}/logs`)
}

const selectProcess = (process) => {
	selectedProcess.value = process
	showProfiles.value = false
}

const handleClickOutsideProfile = (event) => {
	const elements = document.elementsFromPoint(event.clientX, event.clientY)
	if (
		profiles.value &&
		profiles.value.$el !== event.target &&
		!elements.includes(profiles.value.$el) &&
		!profileButton.value.contains(event.target)
	) {
		showProfiles.value = false
	}
}

const toggleProfiles = async () => {
	if (currentProcesses.value.length === 1) return
	showProfiles.value = !showProfiles.value
}

onMounted(() => {
	window.addEventListener('click', handleClickOutsideProfile)
})

onBeforeUnmount(() => {
	window.removeEventListener('click', handleClickOutsideProfile)
	unlistenProcess()
})
</script>

<style scoped lang="scss">
.running-app-bar {
	position: relative;
	display: flex;
	align-items: center;
	min-width: 0;
}

.action-groups {
	display: flex;
	flex-direction: row;
	align-items: center;
	gap: var(--gap-md);
}

.arrow {
	transition: transform 0.2s ease-in-out;
	display: flex;
	align-items: center;
	&.rotate {
		transform: rotate(180deg);
	}
}

.status {
	display: flex;
	flex-direction: row;
	align-items: center;
	gap: 0.5rem;
	border-radius: var(--radius-md);
	border: 1px solid var(--color-divider);
	padding: var(--gap-sm) var(--gap-lg);
}

.running-text {
	display: flex;
	flex-direction: row;
	gap: var(--gap-xs);
	white-space: nowrap;
	overflow: hidden;
	-webkit-user-select: none; /* Safari */
	-ms-user-select: none; /* IE 10 and IE 11 */
	user-select: none;

	&.clickable:hover {
		cursor: pointer;
	}
}

.circle {
	width: 0.5rem;
	height: 0.5rem;
	border-radius: 50%;
	display: inline-block;
	margin-right: 0.25rem;

	&.running {
		background-color: var(--color-brand);
	}

	&.stopped {
		background-color: var(--color-base);
	}
}

.icon-button {
	background-color: rgba(0, 0, 0, 0);
	box-shadow: none;
	width: 1.25rem !important;
	height: 1.25rem !important;

	svg {
		min-width: 1.25rem;
	}

	&.stop {
		color: var(--color-red);
	}
}

.download-enter-active,
.download-leave-active {
	transition:
		opacity 180ms ease,
		transform 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

.download-enter-from,
.download-leave-to {
	opacity: 0;
	transform: translateY(-6px) scale(0.98);
}

.profile-button {
	display: flex;
	flex-direction: row;
	align-items: center;
	gap: var(--gap-sm);
	width: 100%;
	background-color: var(--color-raised-bg);
	box-shadow: none;

	.text {
		margin-right: auto;
	}
}

.profile-card {
	position: absolute;
	top: calc(100% + 0.65rem);
	right: 0;
	z-index: 9;
	background-color: var(--color-raised-bg);
	box-shadow: var(--shadow-raised);
	display: flex;
	flex-direction: column;
	overflow: auto;
	transition: all 0.2s ease-in-out;
	border: 1px solid var(--color-divider);
	padding: var(--gap-md);

	&.hidden {
		transform: translateY(-100%);
	}
}

.link {
	display: flex;
	flex-direction: row;
	align-items: center;
	gap: var(--gap-sm);
	margin: 0;
	color: var(--color-text);
	text-decoration: none;
}

@media (prefers-reduced-motion: reduce) {
	.download-enter-active,
	.download-leave-active {
		transition-duration: 1ms;
	}
}
</style>
