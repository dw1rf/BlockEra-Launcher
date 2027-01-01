<template>
	<div ref="root" class="update-center-root">
		<button
			v-if="updateState && !installState"
			class="launcher-update-shortcut"
			type="button"
			:aria-label="$t('blockera.localized.ru.914a2947940d')"
			@click="installUpdate(true)"
		>
			{{ $t('blockera.ui.fb91e24fa52d')
			}}<span> {{ $t('blockera.localized.ru.784fa80747c4') }}</span>
		</button>
		<button
			ref="trigger"
			v-tooltip="centerLabel"
			class="update-center-trigger"
			type="button"
			:aria-label="centerLabel"
			:class="{
				'has-downloads': taskCount > 0,
				'is-indeterminate': totalProgress === null && taskCount > 0,
			}"
			:style="{ '--completed-turn': `${(totalProgress ?? 0) / 100}turn` }"
			aria-controls="blockera-update-center-dialog"
			:aria-expanded="open"
			@click="toggleCenter"
		>
			<span class="center-icon-ring" aria-hidden="true"><DownloadIcon /></span>
			<span v-if="taskCount" class="center-count" aria-hidden="true">{{ taskCount }}</span>
		</button>
	</div>
	<Teleport to="#teleports">
		<transition name="update-drawer">
			<section
				v-if="open"
				id="blockera-update-center-dialog"
				ref="panel"
				class="update-center-drawer"
				role="dialog"
				aria-modal="false"
				aria-labelledby="blockera-update-center-title"
				tabindex="-1"
				:style="drawerStyle"
			>
				<header>
					<div>
						<h3 id="blockera-update-center-title">
							{{ $t('blockera.localized.ru.179acde72207') }}
						</h3>
						<p>
							{{
								taskCount
									? $t('blockera.dynamic.985c01c178b4', { count: taskCount })
									: $t('blockera.localized.ru.9fdf51a18062')
							}}
						</p>
					</div>
					<button
						type="button"
						:aria-label="$t('blockera.ui.bbfa773e5a63')"
						@click="closeCenter(true)"
					>
						<XIcon />
					</button>
				</header>

				<nav
					class="update-tabs"
					role="tablist"
					:aria-label="$t('blockera.localized.ru.7ed54d394316')"
					@keydown="navigateTabs"
				>
					<button
						id="center-downloads-tab"
						role="tab"
						aria-controls="center-downloads-panel"
						:tabindex="activeTab === 'updates' ? 0 : -1"
						:aria-selected="activeTab === 'updates'"
						:class="{ active: activeTab === 'updates' }"
						@click="activeTab = 'updates'"
					>
						{{ $t('blockera.localized.ru.dbf2a0e234cb') }}
					</button>
					<button
						id="center-notes-tab"
						role="tab"
						aria-controls="center-notes-panel"
						:tabindex="activeTab === 'notes' ? 0 : -1"
						:aria-selected="activeTab === 'notes'"
						:class="{ active: activeTab === 'notes' }"
						@click="activeTab = 'notes'"
					>
						{{ $t('blockera.localized.ru.7b55599e7af5') }}
					</button>
				</nav>

				<div
					v-if="activeTab === 'updates'"
					id="center-downloads-panel"
					role="tabpanel"
					aria-labelledby="center-downloads-tab"
					class="update-tab-panel"
				>
					<section class="download-section" aria-labelledby="active-downloads-title">
						<h4 id="active-downloads-title">{{ $t('blockera.localized.ru.5d4d3bfb3e2f') }}</h4>
						<p v-if="taskCount === 0" class="download-empty">
							{{ $t('blockera.localized.ru.efbcd31fd2ff') }}
						</p>
						<div v-if="installState" class="download-task">
							<div class="task-title">
								<strong>BlockEra Launcher {{ launcherUpdateVersion }}</strong
								><b>{{ launcherUpdateProgress === null ? '' : `${launcherUpdateProgress}%` }}</b>
							</div>
							<div
								class="task-progress"
								role="progressbar"
								:aria-label="$t('blockera.localized.ru.c496773d7120')"
								:aria-valuenow="launcherUpdateProgress ?? undefined"
								aria-valuemin="0"
								aria-valuemax="100"
								:class="{ indeterminate: launcherUpdateProgress === null }"
							>
								<span :style="{ width: `${launcherUpdateProgress ?? 40}%` }" />
							</div>
							<p>
								{{
									launcherUpdateInstalling
										? $t('blockera.localized.ru.9f1f2269ddd0')
										: $t('blockera.localized.ru.7ee9dd10e2c2')
								}}
								· {{ formatDownloadBytes(launcherUpdateDownloadedBytes) }}
							</p>
						</div>
						<article
							v-for="task in modTasks"
							:key="`mod:${modUpdateTaskKey(task)}`"
							class="download-task mod-update-task"
							:data-phase="task.phase"
						>
							<div class="task-title">
								<strong>{{ modTaskTitle(task) }}</strong
								><b>{{
									modUpdateTaskProgress(task) === null ? '' : `${modUpdateTaskProgress(task)}%`
								}}</b>
							</div>
							<div
								v-if="task.phase !== 'queued' || task.cancellationRequested"
								class="task-progress"
								role="progressbar"
								:aria-label="modTaskTitle(task)"
								:aria-valuenow="modUpdateTaskProgress(task) ?? undefined"
								aria-valuemin="0"
								aria-valuemax="100"
								:class="{ indeterminate: modUpdateTaskProgress(task) === null }"
							>
								<span :style="{ width: `${modUpdateTaskProgress(task) ?? 40}%` }" />
							</div>
							<div class="task-details">
								<span>{{ modTaskStatus(task) }}</span>
								<span v-if="modTaskProfile(task)" class="mod-task-profile">{{
									modTaskProfile(task)
								}}</span>
							</div>
							<div
								v-if="
									canCancelModUpdate(task) ||
									(task.cancellationRequested &&
										(task.phase === 'queued' ||
											task.phase === 'starting' ||
											task.phase === 'download'))
								"
								class="task-actions"
							>
								<button
									type="button"
									:aria-label="$t('blockera.dynamic.6a088346ae47', { name: modTaskTitle(task) })"
									:disabled="!canCancelModUpdate(task)"
									@click="cancelTrackedMod(task)"
								>
									{{ $t('blockera.localized.ru.555ad1c0c33d') }}
								</button>
							</div>
						</article>
						<article v-for="task in tasks" :key="task.loading_bar_uuid" class="download-task">
							<div class="task-title">
								<strong>{{ taskTitle(task) }}</strong
								><b>{{
									downloadTaskProgress(task) === null ? '' : `${downloadTaskProgress(task)}%`
								}}</b>
							</div>
							<div
								class="task-progress"
								role="progressbar"
								:aria-label="taskTitle(task)"
								:aria-valuenow="downloadTaskProgress(task) ?? undefined"
								aria-valuemin="0"
								aria-valuemax="100"
								:class="{
									indeterminate: downloadTaskProgress(task) === null,
									paused: task.download_state === 'paused',
								}"
							>
								<span :style="{ width: `${downloadTaskProgress(task) ?? 40}%` }" />
							</div>
							<div class="task-details">
								<span>{{
									task.download_state === 'paused'
										? $t('blockera.ui.781961bc81c2')
										: task.download_state === 'cancelled'
											? $t('blockera.localized.ru.d45b892c55db')
											: downloadMessage(task.message)
								}}</span
								><span v-if="task.downloaded_bytes"
									>{{ formatDownloadBytes(task.downloaded_bytes) }} ·
									{{ formatDownloadSpeed(task.bytes_per_second) }}</span
								>
							</div>
							<div
								v-if="task.download_state && task.download_state !== 'cancelled'"
								class="task-actions"
							>
								<button
									type="button"
									:disabled="pendingActions.has(task.loading_bar_uuid)"
									@click="
										controlTask(task, task.download_state === 'paused' ? 'running' : 'paused')
									"
								>
									{{
										task.download_state === 'paused'
											? $t('blockera.ui.b3bd0b5a7049')
											: $t('blockera.localized.ru.4205b1307e1c')
									}}
								</button>
								<button
									type="button"
									:aria-label="$t('blockera.dynamic.6a088346ae47', { name: taskTitle(task) })"
									:disabled="pendingActions.has(task.loading_bar_uuid)"
									@click="controlTask(task, 'cancelled')"
								>
									{{ $t('blockera.localized.ru.555ad1c0c33d') }}
								</button>
							</div>
						</article>
						<p v-if="tasksError" role="status" class="update-error">
							{{ tasksError }}
							<button type="button" class="retry-tasks" @click="refreshTasks">
								{{ $t('blockera.ui.042c862e4467') }}
							</button>
						</p>
					</section>
					<div v-if="!installState" class="launcher-update" :class="{ available: updateState }">
						<div class="launcher-update-copy">
							<span>{{ $t('blockera.localized.ru.5bccb563109e') }}</span>
							<strong v-if="updateState">{{
								$t('blockera.update.available-version', { version: availableUpdate?.version })
							}}</strong>
							<strong v-else-if="checkingState">{{ $t('blockera.localized.2817459eb07e') }}</strong>
							<strong v-else-if="updateError">{{
								$t('blockera.dynamic.15b0935523d9', { version: currentVersion })
							}}</strong>
							<strong v-else>{{
								$t('blockera.dynamic.e20a8e16de7a', { version: currentVersion })
							}}</strong>
							<small v-if="availableUpdate?.body">{{ availableUpdate.body }}</small>
						</div>
						<button
							v-if="updateState"
							type="button"
							class="install-launcher-update"
							@click="installUpdate(false)"
						>
							<DownloadIcon />
							{{ $t('blockera.ui.fb91e24fa52d') }}
						</button>
					</div>
					<p v-if="updateError" class="update-error">
						{{ $t('blockera.dynamic.2394ed15b0a6', { error: updateError }) }}
					</p>
					<footer v-if="!installState">
						<button
							type="button"
							:disabled="checkingState || installState"
							@click="checkLauncherUpdate"
						>
							<RefreshCwIcon /> {{ $t('blockera.localized.ru.f5a9c44898fc') }}
						</button>
					</footer>
				</div>

				<div
					v-else
					id="center-notes-panel"
					role="tabpanel"
					aria-labelledby="center-notes-tab"
					class="update-tab-panel release-notes-panel"
				>
					<article v-for="note in releaseNotes" :key="note.version" class="release-note">
						<header class="release-note-heading">
							<div>
								<span>{{ $t('blockera.localized.ru.27fff72abca9') }}</span>
								<h4>{{ note.version }}</h4>
							</div>
							<time>{{ note.date }}</time>
						</header>
						<section v-if="note.highlights.length">
							<strong>{{ $t('blockera.localized.ru.413a24839e55') }}</strong>
							<ul>
								<li v-for="item in note.highlights" :key="item">{{ item }}</li>
							</ul>
						</section>
						<section v-if="note.fixes.length">
							<strong>{{ $t('blockera.localized.ru.313fe3d30a98') }}</strong>
							<ul>
								<li v-for="item in note.fixes" :key="item">{{ item }}</li>
							</ul>
						</section>
						<section v-if="note.improvements.length">
							<strong>{{ $t('blockera.localized.ru.464debdd80ea') }}</strong>
							<ul>
								<li v-for="item in note.improvements" :key="item">{{ item }}</li>
							</ul>
						</section>
					</article>
					<a
						class="boosty-card"
						href="https://boosty.to/blockera/donate"
						target="_blank"
						rel="noopener noreferrer"
					>
						<div>
							<strong>{{ $t('blockera.localized.ru.c841575ba66f') }}</strong
							><span>{{ $t('blockera.localized.ru.41c7fabdcbf8') }}</span>
						</div>
						<b>Boosty</b>
					</a>
				</div>
			</section>
		</transition>
	</Teleport>
</template>

<script setup lang="ts">
import { DownloadIcon, RefreshCwIcon, XIcon } from '@modrinth/assets'
import { getVersion } from '@tauri-apps/api/app'
import { type CSSProperties, computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import { releaseNotes } from '@/data/release-notes'
import {
	type DownloadTask,
	combinedTaskProgress,
	downloadTaskProgress,
	formatDownloadBytes,
	formatDownloadSpeed,
	taskFileName,
	visibleDownloadTasks,
} from '@/helpers/download-progress'
import {
	isVisibleModUpdate,
	modUpdateTaskKey,
	modUpdateTaskProgress,
	reconcileNativeModBars,
} from '@/helpers/download-center-mod-tasks'
import { updateCenterOpen, updateCenterTab } from '@/helpers/download-center-view-state'
import { loading_listener } from '@/helpers/events'
import { downloadMessage, launcherMessage } from '@/helpers/launcher-language'
import {
	type ModUpdateTask,
	canCancelModUpdate,
	cancelModUpdate,
	listModUpdateTasks,
} from '@/helpers/mod-update-progress'
import { download_control, progress_bars_list } from '@/helpers/state'
import {
	availableUpdate,
	checkingState,
	checkLauncherUpdate,
	formatUpdaterError,
	installLauncherUpdate,
	installState,
	launcherUpdateDownloadedBytes,
	launcherUpdateInstalling,
	launcherUpdateProgress,
	launcherUpdateVersion,
	updateError,
	updateState,
} from '@/helpers/update'

const root = ref<HTMLElement>()
const trigger = ref<HTMLButtonElement>()
const panel = ref<HTMLElement>()
const open = updateCenterOpen
const openedFromTrigger = ref(false)
const drawerStyle = ref<CSSProperties>({})
const activeTab = updateCenterTab
const currentVersion = ref('')

const nativeSnapshot = ref<DownloadTask[]>([])
const registeredModTasks = computed(listModUpdateTasks)
const modTasks = computed(() => registeredModTasks.value.filter(isVisibleModUpdate))
const tasks = ref<DownloadTask[]>([])
watch(
	[nativeSnapshot, registeredModTasks],
	([native, tracked]) => {
		tasks.value = reconcileNativeModBars(native, tracked)
	},
	{ immediate: true, flush: 'sync', deep: true },
)
const tasksError = ref('')
const pendingActions = ref(new Set<string>())
const taskCount = computed(
	() => tasks.value.length + modTasks.value.length + Number(installState.value),
)
const totalProgress = computed(() =>
	combinedTaskProgress([
		...tasks.value.map(downloadTaskProgress),
		...modTasks.value.map(modUpdateTaskProgress),
		...(installState.value ? [launcherUpdateProgress.value] : []),
	]),
)
const centerLabel = computed(() =>
	taskCount.value
		? launcherMessage('blockera.dynamic.d8a1776b4e0e', { count: taskCount.value }) +
			(totalProgress.value === null
				? ''
				: ' · ' +
					launcherMessage('blockera.dynamic.9e66344f9090', { progress: totalProgress.value }))
		: launcherMessage('blockera.localized.ru.179acde72207'),
)

function taskTitle(task: DownloadTask): string {
	const type = task.bar_type
	if (type.type === 'java_download') return `Java ${type.version}`
	if (type.type === 'project_update' || type.type === 'project_download')
		return taskFileName(type.project_path) || downloadMessage(task.message)
	return (
		type.pack_name ||
		type.profile_name ||
		taskFileName(type.profile_path) ||
		downloadMessage(task.message) ||
		launcherMessage('blockera.dynamic.69eb0cfc8a56')
	)
}

function modTaskTitle(task: ModUpdateTask): string {
	return (
		task.projectName ||
		taskFileName(task.projectPath) ||
		launcherMessage('blockera.ui.final.f1cc1543f5b3')
	)
}

function modTaskProfile(task: ModUpdateTask): string | undefined {
	return task.profileName || taskFileName(task.profilePath)
}

function modTaskStatus(task: ModUpdateTask): string {
	if (task.cancellationRequested && task.phase !== 'commit' && task.phase !== 'finished')
		return launcherMessage('blockera.ui.final.407101aeec57')
	if (task.phase === 'queued') return launcherMessage('blockera.ui.final.667828322d91')
	if (task.phase === 'starting') return launcherMessage('blockera.localized.f440b52bcf7a')
	if (task.phase === 'commit') return launcherMessage('blockera.ui.final.6729fa914e57')
	if (task.phase === 'finished') return launcherMessage('blockera.ui.final.1f5eae23721c')
	return launcherMessage('blockera.localized.ru.7ee9dd10e2c2')
}

async function cancelTrackedMod(task: ModUpdateTask) {
	try {
		await cancelModUpdate(task)
	} catch (error) {
		tasksError.value = formatUpdaterError(error)
	}
}

let disposed = false
let refreshing = false
let refreshAgain = false
let unlisten: (() => void) | undefined
async function refreshTasks() {
	if (disposed) return
	// Native notifications may arrive in bursts; serialize refreshes so old responses cannot overwrite new ones.
	if (refreshing) {
		refreshAgain = true
		return
	}
	refreshing = true
	try {
		do {
			refreshAgain = false
			const snapshot = await progress_bars_list()
			if (!disposed) {
				nativeSnapshot.value = visibleDownloadTasks(snapshot)
				tasksError.value = ''
			}
		} while (refreshAgain && !disposed)
	} catch {
		if (!disposed) tasksError.value = launcherMessage('blockera.dynamic.267743b10299')
	} finally {
		refreshing = false
	}
}

async function controlTask(task: DownloadTask, action: 'running' | 'paused' | 'cancelled') {
	const id = task.loading_bar_uuid
	if (pendingActions.value.has(id)) return
	pendingActions.value.add(id)
	try {
		await download_control(id, action)
		await refreshTasks()
	} catch (error) {
		tasksError.value = formatUpdaterError(error)
	} finally {
		pendingActions.value.delete(id)
	}
}

async function installUpdate(showTasks = false) {
	if (showTasks) {
		activeTab.value = 'updates'
		positionDrawer()
		open.value = true
		openedFromTrigger.value = true
	}
	try {
		await installLauncherUpdate()
	} catch (error) {
		if (!updateError.value) updateError.value = formatUpdaterError(error)
	}
}

function positionDrawer() {
	const header = trigger.value?.closest('.cinematic-topbar, .app-grid-statusbar')
	const bounds = header?.getBoundingClientRect() ?? trigger.value?.getBoundingClientRect()
	const top = Math.min(
		Math.max(0, (bounds?.bottom ?? 0) + 8),
		Math.max(0, window.innerHeight - 160),
	)
	drawerStyle.value = { top: `${Math.round(top)}px` }
}

async function closeCenter(restoreFocus = false) {
	if (!open.value) return
	open.value = false
	await nextTick()
	if (restoreFocus) trigger.value?.focus({ preventScroll: true })
	openedFromTrigger.value = false
}

function toggleCenter() {
	if (open.value) {
		void closeCenter(true)
		return
	}
	openedFromTrigger.value = true
	activeTab.value = 'updates'
	positionDrawer()
	open.value = true
	void refreshTasks()
}

function handleOutside(event: MouseEvent) {
	// A task button may be removed during the click (e.g. cancelling a download).
	// Its original composed path still identifies the drawer as the intended target.
	const path = event.composedPath()
	// The download drawer is nonmodal; shell navigation must not drop its state.
	if (
		path.some(
			(target) =>
				target instanceof Element &&
				target.matches(
					'.cinematic-nav-link[href], .cinematic-brand[href], .cinematic-project-back',
				),
		)
	)
		return
	if (
		open.value &&
		root.value &&
		panel.value &&
		!path.includes(root.value) &&
		!path.includes(panel.value)
	) {
		void closeCenter(false)
	}
}

async function navigateTabs(event: KeyboardEvent) {
	if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return
	event.preventDefault()
	activeTab.value =
		event.key === 'Home'
			? 'updates'
			: event.key === 'End'
				? 'notes'
				: activeTab.value === 'updates'
					? 'notes'
					: 'updates'
	await nextTick()
	panel.value
		?.querySelector<HTMLButtonElement>(
			activeTab.value === 'updates' ? '#center-downloads-tab' : '#center-notes-tab',
		)
		?.focus()
}

function handleKey(event: KeyboardEvent) {
	if (event.key === 'Escape' && open.value) {
		event.stopPropagation()
		void closeCenter(true)
	}
}

watch(open, async (isOpen) => {
	if (!isOpen) return
	await nextTick()
	positionDrawer()
	if (openedFromTrigger.value) panel.value?.focus({ preventScroll: true })
})

onMounted(async () => {
	document.addEventListener('click', handleOutside)
	document.addEventListener('keydown', handleKey)
	window.addEventListener('resize', positionDrawer)
	window.addEventListener('scroll', positionDrawer, true)
	try {
		const stop = await loading_listener(() => void refreshTasks())
		if (disposed) {
			stop()
			return
		}
		unlisten = stop
	} catch {
		tasksError.value = launcherMessage('blockera.dynamic.44569b55fce5')
	}
	void refreshTasks()
	if (open.value) {
		await nextTick()
		positionDrawer()
	}
	try {
		currentVersion.value = await getVersion()
	} catch {
		currentVersion.value = ''
	}
	if (disposed) return
	const seenKey = 'blockera-release-notes-seen'
	if (
		releaseNotes.some((note) => note.version === currentVersion.value) &&
		localStorage.getItem(seenKey) !== currentVersion.value
	) {
		if (!open.value) {
			activeTab.value = 'notes'
			positionDrawer()
			open.value = true
		}
		localStorage.setItem(seenKey, currentVersion.value)
	}
	void checkLauncherUpdate()
})

onBeforeUnmount(() => {
	disposed = true
	unlisten?.()
	document.removeEventListener('click', handleOutside)
	document.removeEventListener('keydown', handleKey)
	window.removeEventListener('resize', positionDrawer)
	window.removeEventListener('scroll', positionDrawer, true)
})
</script>

<style scoped lang="scss">
.update-center-root {
	position: relative;
	display: flex;
	align-items: center;
	gap: 0.25rem;
	flex: 0 0 auto;
}
.update-center-trigger {
	position: relative;
	width: 2.75rem;
	height: 2.75rem;
	display: grid;
	place-items: center;
	color: #d8b3ff;
	background: transparent;
	border: 1px solid transparent;
	border-radius: 9px;
	cursor: pointer;
}
.update-center-trigger:hover,
.update-center-trigger[aria-expanded='true'] {
	background: rgba(255, 255, 255, 0.07);
}
.center-icon-ring {
	display: grid;
	place-items: center;
	width: 2rem;
	height: 2rem;
	border-radius: 50%;
	border: 2px solid transparent;
}
.has-downloads .center-icon-ring {
	background:
		linear-gradient(#171021, #171021) padding-box,
		conic-gradient(#c084fc var(--completed-turn), #453355 0) border-box;
}
.is-indeterminate .center-icon-ring {
	border-right-color: #c084fc;
	border-bottom-color: #c084fc;
	background: #171021;
}
.update-center-trigger svg {
	width: 1.15rem;
	height: 1.15rem;
}
.center-count {
	position: absolute;
	min-width: 1rem;
	height: 1rem;
	right: 0;
	top: 0;
	display: grid;
	place-items: center;
	padding-inline: 0.15rem;
	color: white;
	background: #8b36e0;
	border: 1px solid #0b0e16;
	border-radius: 999px;
	font-size: 0.65rem;
	font-weight: 750;
}
.launcher-update-shortcut {
	color: #fff;
	background: #702bb7;
	border: 0;
	border-radius: 9px;
	padding: 0 0.65rem;
	height: 2.75rem;
	white-space: nowrap;
	font: inherit;
	font-size: 0.8rem;
	font-weight: 750;
	cursor: pointer;
}
.launcher-update-shortcut:disabled {
	opacity: 0.7;
	cursor: wait;
}
.update-center-drawer {
	position: fixed;
	top: 5rem;
	right: 0;
	bottom: 0;
	z-index: 1;
	display: grid;
	grid-template-rows: auto auto minmax(0, 1fr);
	width: min(28rem, 100vw);
	box-sizing: border-box;
	overflow: hidden;
	padding: 1rem;
	color: #f7f4fb;
	background: #101520;
	border: 1px solid #383e4c;
	border-radius: 14px 0 0 0;
	box-shadow: -16px 8px 38px #0008;
	outline: none;
}
.update-center-drawer h3 {
	color: #f7f4fb;
	font-size: 1.13rem;
	margin: 0;
}
.update-center-drawer > header p {
	color: #b7bfce;
	font-size: 0.8rem;
	margin: 0.25rem 0 0;
}
.update-center-drawer button:focus-visible,
.update-center-trigger:focus-visible,
.launcher-update-shortcut:focus-visible {
	outline: 2px solid #c084fc;
	outline-offset: 3px;
}
@media (max-width: 1280px) {
	.launcher-update-shortcut span {
		display: none;
	}
}
.update-center-drawer > header {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 10px;
}
.update-center-drawer > header div {
	display: flex;
	flex-direction: column;
}
.release-note-heading span {
	color: #b96dff;
	font-size: 9px;
	font-weight: 850;
	letter-spacing: 0.13em;
}
.update-center-drawer button {
	font: inherit;
	color: inherit;
	border: 0;
	cursor: pointer;
}
.update-center-drawer > header button {
	width: 2.75rem;
	height: 2.75rem;
	display: grid;
	place-items: center;
	background: transparent;
	border-radius: 5px;
}
.update-center-drawer > header svg {
	width: 16px;
}
.update-tabs {
	display: grid;
	grid-template-columns: 1fr 1fr;
	gap: 0;
	margin-top: 12px;
	padding: 0;
	background: transparent;
	border-bottom: 1px solid #343b49;
}
.update-tabs button {
	padding: 0.75rem;
	color: #b7bfce;
	background: transparent;
	border-radius: 0;
	font-size: 11px;
	font-weight: 750;
}
.update-tabs button.active {
	color: #f2e8ff;
	background: transparent;
	box-shadow: inset 0 -2px #b96dff;
}
.update-tab-panel {
	margin-top: 11px;
	min-height: 0;
	overflow-y: auto;
	overflow-x: hidden;
	overscroll-behavior: contain;
	scrollbar-gutter: stable;
}
.download-section {
	padding: 0.25rem 0 0.75rem;
}
.download-section h4 {
	margin: 0.5rem 0;
	font-size: 0.92rem;
	color: #f7f4fb;
}
.download-empty {
	margin: 0.6rem 0;
	padding: 0.85rem;
	background: #161a27;
	border-radius: 10px;
	color: #b7bfce;
	font-size: 0.8rem;
	line-height: 1.45;
}
.download-task {
	padding: 0.85rem 0;
	border-bottom: 1px solid #343b49;
	display: flex;
	flex-direction: column;
	gap: 0.55rem;
	min-width: 0;
}
.task-title,
.task-details {
	display: flex;
	gap: 0.75rem;
	justify-content: space-between;
	align-items: baseline;
}
.task-title strong {
	font-size: 0.9rem;
	min-width: 0;
	overflow-wrap: anywhere;
}
.task-title b {
	color: #d9b5ff;
	font-size: 0.8rem;
	font-variant-numeric: tabular-nums;
	white-space: nowrap;
}
.task-details,
.download-task p {
	color: #b7bfce;
	font-size: 0.75rem;
	line-height: 1.4;
	margin: 0;
	flex-wrap: wrap;
	overflow-wrap: anywhere;
}
.task-progress {
	position: relative;
	overflow: hidden;
	height: 0.3rem;
	background: #2b3141;
	border-radius: 99px;
}
.task-progress > span {
	display: block;
	height: 100%;
	background: #c084fc;
	border-radius: inherit;
	transition: width 180ms ease;
}
.task-progress.indeterminate > span {
	animation: task-pulse 1.1s ease-in-out infinite alternate;
}
.task-progress.paused > span {
	background: #9ba1ae;
	animation-play-state: paused;
}
@keyframes task-pulse {
	from {
		transform: translateX(0);
	}
	to {
		transform: translateX(150%);
	}
}
.task-actions {
	display: flex;
	gap: 0.5rem;
	flex-wrap: wrap;
}
.task-actions button {
	padding: 0.5rem 0.75rem;
	min-height: 2.25rem;
	background: #232938;
	border-radius: 0.5rem;
	font-size: 0.75rem;
}
.retry-tasks {
	color: #e9d5ff !important;
	background: transparent;
	text-decoration: underline;
}
.task-actions button:disabled {
	opacity: 0.55;
	cursor: not-allowed;
}
.mod-task-profile {
	max-width: 100%;
	color: #a5aebe;
}
.task-actions button:hover {
	background: #383145;
}
.task-actions button:last-child {
	color: #ffb1c2;
}
.launcher-update {
	padding: 12px 0;
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 12px;
	background: transparent;
	border: 0;
	border-bottom: 1px solid #343b49;
	border-radius: 0;
}
.launcher-update.available {
	background: transparent;
	border-color: #514163;
}
.launcher-update-copy {
	min-width: 0;
	display: flex;
	flex-direction: column;
}
.launcher-update-copy > span {
	color: #bd76ff;
	font-size: 9px;
	font-weight: 850;
	letter-spacing: 0.12em;
}
.launcher-update-copy strong {
	margin-top: 3px;
	font-size: 13px;
}
.launcher-update-copy small {
	max-width: 260px;
	margin-top: 3px;
	overflow: hidden;
	color: #9ba1ae;
	font-size: 10px;
	text-overflow: ellipsis;
	white-space: nowrap;
}
.install-launcher-update {
	flex: none;
	padding: 8px 10px;
	display: flex;
	align-items: center;
	gap: 6px;
	color: white !important;
	background: #702bb7;
	border-radius: 6px;
	font-size: 10px !important;
	font-weight: 800 !important;
}
.install-launcher-update svg {
	width: 14px;
}
.release-notes-panel {
	display: flex;
	flex-direction: column;
	gap: 6px;
}
.update-tab-panel > footer {
	margin-top: 11px;
}
.update-tab-panel > footer button {
	padding: 9px 0;
	display: flex;
	align-items: center;
	gap: 6px;
	color: #aeb3bf;
	background: transparent;
	border-radius: 0;
	font-size: 11px;
}
.update-tab-panel > footer svg {
	width: 14px;
}
.update-center-drawer button:disabled {
	opacity: 0.5;
	cursor: wait;
}
.update-error {
	margin: 10px 0 0;
	padding: 9px;
	color: #ff9bb2;
	background: rgba(255, 70, 110, 0.08);
	border-radius: 9px;
	font-size: 10px;
	white-space: pre-wrap;
	word-break: break-word;
}
.release-note {
	padding: 12px;
	border: 1px solid rgba(255, 255, 255, 0.07);
	border-radius: 13px;
	background: rgba(255, 255, 255, 0.03);
}
.release-note-heading {
	display: flex;
	align-items: center;
	justify-content: space-between;
}
.release-note-heading div {
	display: flex;
	flex-direction: column;
}
.release-note-heading h4 {
	margin: 2px 0 0;
	font-size: 15px;
}
.release-note-heading time {
	color: #858c9a;
	font-size: 10px;
}
.release-note section {
	margin-top: 10px;
}
.release-note section > strong {
	color: #dfc5ff;
	font-size: 11px;
}
.release-note ul {
	margin: 5px 0 0;
	padding-left: 17px;
	color: #aeb3bf;
	font-size: 10px;
	line-height: 1.45;
}
.boosty-card {
	margin-top: 4px;
	padding: 12px;
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 12px;
	color: inherit;
	background: linear-gradient(135deg, rgba(145, 57, 237, 0.24), rgba(103, 33, 200, 0.12));
	border: 1px solid rgba(196, 130, 255, 0.26);
	border-radius: 13px;
	text-decoration: none;
}
.boosty-card div {
	display: flex;
	flex-direction: column;
}
.boosty-card strong {
	font-size: 12px;
}
.boosty-card span {
	margin-top: 3px;
	color: #9da3b1;
	font-size: 10px;
}
.boosty-card b {
	padding: 7px 9px;
	color: white;
	background: #f15f2c;
	border-radius: 8px;
	font-size: 10px;
}
.update-drawer-enter-active,
.update-drawer-leave-active {
	transition:
		opacity 170ms ease,
		transform 170ms ease;
}
.update-drawer-enter-from,
.update-drawer-leave-to {
	opacity: 0;
	transform: translateX(100%);
}
@media (prefers-reduced-motion: reduce) {
	.update-drawer-enter-active,
	.update-drawer-leave-active {
		transition-duration: 1ms;
	}
	.task-progress > span {
		transition: none;
		animation: none;
	}
}
</style>
