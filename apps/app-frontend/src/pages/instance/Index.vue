<template>
	<div v-if="instance" class="blockera-instance">
		<section
			class="instance-hero"
			@contextmenu.prevent.stop="(event) => handleRightClick(event, instance.path)"
		>
			<ExportModal ref="exportModal" :instance="instance" />
			<InstanceSettingsModal ref="settingsModal" :instance="instance" :offline="offline" />
			<div class="instance-hero-main">
				<div class="instance-identity">
					<span class="instance-eyebrow">{{ $t('blockera.localized.bbe716c14000') }}</span>
					<h1>{{ instance.name }}</h1>
					<div class="instance-meta">
						<span><GameIcon /> {{ instance.game_version }}</span>
						<span class="capitalize">{{ instance.loader }}</span>
						<span
							><TimerIcon />
							{{ timePlayed > 0 ? timePlayedHumanized : $t('blockera.ui.6e46a0f17494') }}</span
						>
					</div>
				</div>
			</div>
			<div class="instance-primary-actions">
				<button
					v-if="instance.install_stage !== 'installed'"
					class="instance-play repair"
					:disabled="repairing"
					@click="repairInstance()"
				>
					<DownloadIcon />
					{{ repairing ? $t('blockera.ui.0c43c38d9ef0') : $t('blockera.ui.e6619b65c69f') }}
				</button>
				<button
					v-else-if="playing"
					class="instance-play stop"
					@click="stopInstance('InstancePage')"
				>
					<StopCircleIcon /> {{ $t('blockera.ui.9e253470c876') }}
				</button>
				<button
					v-else
					class="instance-play"
					:disabled="loading"
					@click="startInstance('InstancePage')"
				>
					<PlayIcon />
					{{ loading ? $t('blockera.ui.e5f58095ac29') : $t('blockera.ui.5d12bd53552c') }}
				</button>
				<button
					class="instance-icon-action"
					:aria-label="$t('blockera.localized.29178a29ccf9')"
					@click="settingsModal.show()"
				>
					<SettingsIcon />
				</button>
				<button
					class="instance-icon-action"
					:aria-label="$t('blockera.ui.565c7f6f9c1a')"
					@click="$refs.exportModal.show()"
				>
					<PackageIcon />
				</button>
			</div>
		</section>

		<section class="instance-health-strip">
			<div>
				<span class="health-dot" :class="healthState.tone"></span
				><span
					><small>{{ $t('blockera.localized.ru.67a58d4dddc6') }}</small
					><strong>{{ healthState.label }}</strong></span
				>
			</div>
			<div>
				<DownloadIcon /><span
					><small>{{ $t('blockera.localized.ru.90f804da8f0f') }}</small
					><strong>{{ updateSummary }}</strong></span
				>
			</div>
			<div>
				<GameIcon /><span
					><small>{{
						instance.loader === 'horizon' ? $t('blockera.localized.ru.bf8bf381035a') : 'JAVA'
					}}</small
					><strong>{{
						instance.loader === 'horizon' ? 'Horizon · Rust' : optimalJavaLabel
					}}</strong></span
				>
			</div>
			<div>
				<PackageIcon /><span
					><small>{{ $t('blockera.localized.ru.9425088ecdd9') }}</small
					><strong>{{ backupSummaryLabel }}</strong></span
				>
			</div>
		</section>

		<div class="instance-layout">
			<main class="instance-content-card">
				<div v-if="instance.loader === 'horizon'" id="horizon-log-slot" />
				<nav class="instance-tabs" :aria-label="$t('blockera.localized.ru.b447cba79aa4')">
					<router-link v-for="tab in tabs" :key="tab.href" :to="tab.href">{{
						tab.label
					}}</router-link>
					<button type="button" @click="settingsModal.show()">
						{{ $t('blockera.ui.c7f73bb54d92') }}
					</button>
				</nav>
				<RouterView v-slot="{ Component }" :key="instance.path">
					<template v-if="Component">
						<Suspense :key="instance.path">
							<component
								:is="Component"
								:instance="instance"
								:options="options"
								:offline="offline"
								:playing="playing"
								:versions="modrinthVersions"
								:installed="instance.install_stage !== 'installed'"
								@play="updatePlayState"
								@stop="() => stopInstance('InstanceSubpage')"
							></component>
							<template #fallback>
								<div
									class="local-section-skeleton"
									:aria-label="$t('blockera.localized.ru.5e2709e0a12a')"
								>
									<span></span><span></span><span></span>
								</div>
							</template>
						</Suspense>
					</template>
				</RouterView>
			</main>
			<aside class="instance-quick-panel">
				<div class="quick-panel-heading">
					<span>{{ $t('blockera.localized.ru.ddba3e9529a3') }}</span
					><strong>{{ $t('blockera.localized.ru.9cd70a644ce0') }}</strong>
				</div>
				<button
					v-for="folder in quickFolders"
					:key="folder.id"
					@click="
						folder.id === 'backups'
							? router.push(`/instance/${encodeURIComponent(instance.path)}/worlds`)
							: openProfileFolder(instance.path, folder.id)
					"
				>
					<FolderOpenIcon /><span
						><strong>{{ folder.label }}</strong
						><small>{{ folder.description }}</small></span
					>
				</button>
				<button class="backup-toggle" @click="toggleAutomaticBackups">
					<span class="toggle-indicator" :class="{ enabled: automaticBackups }"></span>
					<span
						><strong>{{ $t('blockera.ui.8a772f3c6b5f') }}</strong
						><small>{{ nextBackupLabel }}</small></span
					>
				</button>
				<button class="quick-backup" :disabled="creatingBackup" @click="createManualBackup">
					<PackageIcon /><span
						><strong>{{
							creatingBackup
								? $t('blockera.localized.ru.94e766e04212')
								: $t('blockera.localized.ru.cfa6569a0f70')
						}}</strong
						><small>{{
							backupActionStatus || $t('blockera.localized.ru.0949fe70a990')
						}}</small></span
					>
				</button>
				<button class="quick-repair" :disabled="repairing" @click="repairInstance">
					<DownloadIcon /><span
						><strong>{{ $t('blockera.ui.4fe284aa847a') }}</strong
						><small>{{ $t('blockera.localized.ru.9a01c5ee43f4') }}</small></span
					>
				</button>
			</aside>
		</div>
		<ContextMenu ref="options" @option-clicked="handleOptionsClick">
			<template #play> <PlayIcon /> {{ $t('blockera.ui.5d12bd53552c') }} </template>
			<template #stop> <StopCircleIcon /> {{ $t('blockera.ui.9e253470c876') }} </template>
			<template #add_content> <PlusIcon /> {{ $t('blockera.ui.b53526456e1c') }} </template>
			<template #edit> <EditIcon /> {{ $t('blockera.ui.5301648dcf6b') }} </template>
			<template #copy_path> <ClipboardCopyIcon /> {{ $t('blockera.ui.9804556fd4b8') }} </template>
			<template #open_folder> <FolderOpenIcon /> {{ $t('blockera.ui.f963014162aa') }} </template>
			<template #copy_link>
				<ClipboardCopyIcon /> {{ $t('blockera.localized.ru.69d7d7248a02') }}
			</template>
			<template #open_link>
				<GlobeIcon /> {{ $t('blockera.ui.f16fceebe8ec') }} <ExternalIcon />
			</template>
			<template #copy_names><EditIcon />{{ $t('blockera.ui.8e2bdc99ce2a') }}</template>
			<template #copy_slugs><HashIcon />{{ $t('blockera.ui.8e3b3f51939e') }}</template>
			<template #copy_links><GlobeIcon />{{ $t('blockera.localized.ru.2c7c18336b5a') }}</template>
			<template #toggle><EditIcon />{{ $t('blockera.ui.d2de5d61f95f') }}</template>
			<template #disable><XIcon />{{ $t('blockera.ui.bdc16fe15871') }}</template>
			<template #enable><CheckCircleIcon />{{ $t('blockera.ui.745d209fc42c') }}</template>
			<template #hide_show><EyeIcon />{{ $t('blockera.ui.521977540f00') }}</template>
			<template #update_all><UpdatedIcon />{{ $t('blockera.localized.ru.1ca9a181f0aa') }}</template>
			<template #filter_update><UpdatedIcon />{{ $t('blockera.ui.b4b2734a2398') }}</template>
		</ContextMenu>
	</div>
	<div v-else class="blockera-instance instance-shell" :aria-label="$t('blockera.ui.cb8f0ceaaa3a')">
		<section class="instance-hero shell-block"></section>
		<section class="instance-health-strip shell-block"></section>
		<div class="instance-layout">
			<main class="instance-content-card shell-block"></main>
			<aside class="instance-quick-panel shell-block"></aside>
		</div>
	</div>
</template>
<script setup>
import { useRelativeTime } from '@modrinth/ui'
import { launcherMessage } from '@/helpers/launcher-language'
import {
	CheckCircleIcon,
	ClipboardCopyIcon,
	DownloadIcon,
	EditIcon,
	ExternalIcon,
	EyeIcon,
	FolderOpenIcon,
	GameIcon,
	GlobeIcon,
	HashIcon,
	PackageIcon,
	PlayIcon,
	PlusIcon,
	SettingsIcon,
	StopCircleIcon,
	TimerIcon,
	UpdatedIcon,
	XIcon,
} from '@modrinth/assets'
import { injectNotificationManager } from '@modrinth/ui'
import dayjs from 'dayjs'
import duration from 'dayjs/plugin/duration'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import ContextMenu from '@/components/ui/ContextMenu.vue'
import ExportModal from '@/components/ui/ExportModal.vue'
import InstanceSettingsModal from '@/components/ui/modal/InstanceSettingsModal.vue'
import { trackEvent } from '@/helpers/analytics'
import {
	backupProfileWorlds,
	listWorldBackups,
	migrateLegacyWorldBackupSettings,
	setWorldBackupSettings,
} from '@/helpers/backups'
import { get_project, get_version_many } from '@/helpers/cache.js'
import { process_listener, profile_listener, world_backup_listener } from '@/helpers/events'
import { formatJavaLabel } from '@/helpers/java-label'
import { get_by_profile_path } from '@/helpers/process'
import {
	finish_install,
	get,
	get_full_path,
	get_optimal_jre_key,
	kill,
	run,
} from '@/helpers/profile'
import { openProfileFolder, showProfileInFolder } from '@/helpers/utils.js'
import { handleSevereError } from '@/store/error.js'
import { useSelectedInstance } from '@/store/selected-instance'
import { useBreadcrumbs } from '@/store/state'

dayjs.extend(duration)

const { handleError } = injectNotificationManager()
const route = useRoute()

const router = useRouter()
const breadcrumbs = useBreadcrumbs()
const selectedInstanceStore = useSelectedInstance()

const offline = ref(!navigator.onLine)
window.addEventListener('offline', () => {
	offline.value = true
})
window.addEventListener('online', () => {
	offline.value = false
})

const instance = ref()
const modrinthVersions = ref([])
const playing = ref(false)
const loading = ref(false)
const repairing = ref(false)
const optimalJavaLabel = ref(launcherMessage('blockera.dynamic.1e877d923461'))
const backupSettings = ref({ enabled: false, intervalMinutes: 60, retentionPerWorld: 5 })
const automaticBackups = ref(backupSettings.value.enabled)
const pendingBackupBatch = ref(false)
const worldBackupActive = ref(false)
const creatingBackup = computed(() => pendingBackupBatch.value || worldBackupActive.value)
const backupActionStatus = ref('')
const latestBackupAt = ref(null)

const formatRelativeTime = useRelativeTime()
const backupSummaryLabel = computed(() => {
	if (latestBackupAt.value)
		return launcherMessage('blockera.backup.last', {
			time: formatRelativeTime(latestBackupAt.value),
		})
	return automaticBackups.value
		? launcherMessage('blockera.dynamic.2defd8b9294a')
		: launcherMessage('blockera.dynamic.50c716086a5d')
})
const nextBackupLabel = computed(() => {
	if (!automaticBackups.value) return launcherMessage('blockera.dynamic.29623c0fa988')
	return launcherMessage('blockera.dynamic.71b40c659880')
})

async function refreshBackupStatus() {
	if (!instance.value?.path) return
	const backups = await listWorldBackups(instance.value.path).catch(() => [])
	latestBackupAt.value = backups[0]?.createdAt ?? null
}

async function fetchInstance() {
	instance.value = await get(route.params.id).catch(handleError)
	if (!instance.value?.path) return
	selectedInstanceStore.setSelectedInstance(instance.value.path)
	breadcrumbs.setName(
		'Instance',
		instance.value.name.length > 40
			? instance.value.name.substring(0, 40) + '...'
			: instance.value.name,
	)
	breadcrumbs.setContext({ name: instance.value.name, link: route.path, query: route.query })
	void refreshBackupStatus()
	void updatePlayState()
	void get_optimal_jre_key(route.params.id)
		.then((optimalJava) => (optimalJavaLabel.value = formatJavaLabel(optimalJava)))
		.catch(() => (optimalJavaLabel.value = launcherMessage('blockera.dynamic.657510d2533e')))

	if (!offline.value && instance.value.linked_data && instance.value.linked_data.project_id) {
		get_project(instance.value.linked_data.project_id, 'must_revalidate')
			.catch(handleError)
			.then((project) => {
				if (project && project.versions) {
					get_version_many(project.versions, 'must_revalidate')
						.catch(handleError)
						.then((versions) => {
							modrinthVersions.value = versions.sort(
								(a, b) => dayjs(b.date_published) - dayjs(a.date_published),
							)
						})
				}
			})
	}
}

async function updatePlayState() {
	const runningProcesses = await get_by_profile_path(route.params.id).catch(handleError)

	playing.value = runningProcesses.length > 0
}

watch(
	() => route.params.id,
	async () => {
		if (route.params.id && route.path.startsWith('/instance')) {
			void fetchInstance()
		}
	},
)

const basePath = computed(() => `/instance/${encodeURIComponent(route.params.id)}`)

const tabs = computed(() => [
	{
		label: launcherMessage('blockera.ui.0efc2e6be4c2'),
		href: `${basePath.value}`,
	},
	{
		label: launcherMessage('blockera.ui.4f9be057f0ea'),
		href: `${basePath.value}/content`,
	},
	{
		label: launcherMessage('blockera.ui.8e4d9728828a'),
		href: `${basePath.value}/worlds`,
	},
	{
		label: launcherMessage('blockera.ui.126dd3b70a5c'),
		href: `${basePath.value}/logs`,
	},
])

const options = ref(null)

const startInstance = async (context) => {
	loading.value = true
	try {
		await run(route.params.id)
		playing.value = true
	} catch (err) {
		handleSevereError(err, { profilePath: route.params.id })
	}
	loading.value = false

	trackEvent('InstanceStart', {
		loader: instance.value.loader,
		game_version: instance.value.game_version,
		source: context,
	})
}

const stopInstance = async (context) => {
	playing.value = false
	await kill(route.params.id).catch(handleError)

	trackEvent('InstanceStop', {
		loader: instance.value.loader,
		game_version: instance.value.game_version,
		source: context,
	})
}

const repairInstance = async () => {
	if (repairing.value) return
	repairing.value = true
	if (automaticBackups.value) {
		try {
			const backup = await backupProfileWorlds(instance.value.path, 'pre_repair')
			if (
				backup.failures.length > 0 &&
				!window.confirm(
					launcherMessage('blockera.dynamic.4a63adcdbd3b', { count: backup.failures.length }),
				)
			) {
				repairing.value = false
				return
			}
		} catch {
			if (!window.confirm(launcherMessage('blockera.dynamic.839a4285eee1'))) {
				repairing.value = false
				return
			}
		}
	}
	await finish_install(instance.value).catch(handleError)
	repairing.value = false
}

async function toggleAutomaticBackups() {
	const previous = automaticBackups.value
	automaticBackups.value = !previous
	backupSettings.value.enabled = automaticBackups.value
	try {
		await setWorldBackupSettings(backupSettings.value)
	} catch (error) {
		automaticBackups.value = previous
		backupSettings.value.enabled = previous
		handleError(error)
	}
}

async function createManualBackup() {
	if (creatingBackup.value) return
	pendingBackupBatch.value = true
	backupActionStatus.value = ''
	try {
		const result = await backupProfileWorlds(instance.value.path, 'manual')
		backupActionStatus.value =
			result.failures.length > 0
				? launcherMessage('blockera.dynamic.064e1beb0706', {
						count: result.count,
						errors: result.failures.length,
					})
				: launcherMessage('blockera.dynamic.e9af3f813adf', {
						count: result.count,
						size: (result.totalBytes / 1024 / 1024).toFixed(1),
					})
		await refreshBackupStatus()
	} catch (error) {
		backupActionStatus.value = launcherMessage('blockera.dynamic.c8aa65a23c42')
		handleError(error)
	} finally {
		pendingBackupBatch.value = false
	}
}

const quickFolders = computed(() => [
	{
		id: 'root',
		label: launcherMessage('blockera.dynamic.4ee4c0367c24'),
		description: launcherMessage('blockera.dynamic.f047b4cc2297'),
	},
	...(instance.value?.loader === 'horizon'
		? [
				{
					id: 'horizon_native_mods',
					label: launcherMessage('blockera.dynamic.7af9340a0294'),
					description: launcherMessage('blockera.dynamic.91c1f6e5759c'),
				},
				{
					id: 'horizon_mods',
					label: launcherMessage('blockera.dynamic.43fa7326636a'),
					description: launcherMessage('blockera.dynamic.689ff3d9f2b8'),
				},
			]
		: [
				{
					id: 'mods',
					label: launcherMessage('blockera.ui.cc459f63a7ae'),
					description: launcherMessage('blockera.dynamic.f3a0ab651eb1'),
				},
			]),
	{
		id: 'resource_packs',
		label: launcherMessage('blockera.ui.5aa8824d5c30'),
		description: launcherMessage('blockera.dynamic.2f111014c8a8'),
	},
	{
		id: 'shader_packs',
		label: launcherMessage('blockera.ui.92973587e76f'),
		description: launcherMessage('blockera.dynamic.ab967732485c'),
	},
	{
		id: 'saves',
		label: launcherMessage('blockera.ui.8e4d9728828a'),
		description: launcherMessage('blockera.dynamic.2a8a795c822b'),
	},
	{
		id: 'backups',
		label: launcherMessage('blockera.ui.530cc25bdc7d'),
		description: launcherMessage('blockera.dynamic.71b087cb4f92'),
	},
])

const healthState = computed(() => {
	if (offline.value)
		return { label: launcherMessage('blockera.dynamic.1e07adeda5c9'), tone: 'warning' }
	if (instance.value?.install_stage !== 'installed')
		return { label: launcherMessage('blockera.dynamic.c8a8c8adee5c'), tone: 'danger' }
	return { label: launcherMessage('blockera.localized.11c5a1b8fd12'), tone: 'success' }
})

const updateSummary = computed(() => {
	if (offline.value) return launcherMessage('blockera.dynamic.5c033c4c2a00')
	if (
		instance.value?.linked_data &&
		modrinthVersions.value[0]?.id !== instance.value.linked_data.version_id
	) {
		return launcherMessage('blockera.dynamic.5ce4599d598e')
	}
	return launcherMessage('blockera.dynamic.ff2697675abc')
})

const handleRightClick = (event) => {
	const baseOptions = [
		{ name: 'add_content' },
		{ type: 'divider' },
		{ name: 'edit' },
		{ name: 'open_folder' },
		{ name: 'copy_path' },
	]

	options.value.showMenu(
		event,
		instance.value,
		playing.value
			? [
					{
						name: 'stop',
						color: 'danger',
					},
					...baseOptions,
				]
			: [
					{
						name: 'play',
						color: 'primary',
					},
					...baseOptions,
				],
	)
}

const handleOptionsClick = async (args) => {
	switch (args.option) {
		case 'play':
			await startInstance('InstancePageContextMenu')
			break
		case 'stop':
			await stopInstance('InstancePageContextMenu')
			break
		case 'add_content':
			await router.push({
				path: `/browse/${instance.value.loader === 'vanilla' ? 'datapack' : 'mod'}`,
				query: { i: route.params.id },
			})
			break
		case 'edit':
			await router.push({
				path: `/instance/${encodeURIComponent(route.params.id)}`,
				query: { action: 'settings' },
			})
			break
		case 'open_folder':
			await showProfileInFolder(instance.value.path)
			break
		case 'copy_path': {
			const fullPath = await get_full_path(instance.value.path)
			await navigator.clipboard.writeText(fullPath)
			break
		}
	}
}

let unlistenProfiles = () => {}
let unlistenProcesses = () => {}
let unlistenBackups = () => {}

onMounted(async () => {
	void fetchInstance()
	void migrateLegacyWorldBackupSettings()
		.then((settings) => {
			backupSettings.value = settings
			automaticBackups.value = settings.enabled
		})
		.catch(() => {})
	unlistenProfiles = await profile_listener(async (event) => {
		if (event.profile_path_id !== route.params.id) return
		if (event.event === 'removed') {
			await router.push({ path: '/' })
			return
		}
		instance.value = await get(route.params.id).catch(handleError)
	})
	unlistenProcesses = await process_listener((event) => {
		if (event.event === 'finished' && event.profile_path_id === route.params.id) {
			playing.value = false
		}
	})
	unlistenBackups = await world_backup_listener((event) => {
		if (event.profile !== instance.value?.path) return
		worldBackupActive.value = event.state === 'started'
		if (event.state === 'completed') {
			backupActionStatus.value = launcherMessage('blockera.dynamic.b78970f138df', {
				size: ((event.size ?? 0) / 1024 / 1024).toFixed(1),
			})
			void refreshBackupStatus()
		} else if (event.state === 'deferred') {
			backupActionStatus.value = launcherMessage('blockera.dynamic.5ca42acfeac3', {
				name: event.world ?? '',
			})
		} else if (event.state === 'cancelled') {
			backupActionStatus.value = launcherMessage('blockera.dynamic.92fd2bf32039')
		} else if (event.state === 'failed') {
			backupActionStatus.value = event.error || launcherMessage('blockera.dynamic.c8aa65a23c42')
		}
	})
})

const settingsModal = ref()
const exportModal = ref()

watch(
	[() => route.query.action, settingsModal, exportModal],
	async ([action, settings, exportDialog]) => {
		const dialog = action === 'settings' ? settings : action === 'export' ? exportDialog : null
		if (!dialog) return
		dialog.show()
		const { action: _action, ...query } = route.query
		await router.replace({ path: route.path, query })
	},
	{ immediate: true, flush: 'post' },
)

const timePlayed = computed(() => {
	return (instance.value?.recent_time_played ?? 0) + (instance.value?.submitted_time_played ?? 0)
})

const timePlayedHumanized = computed(() => {
	const duration = dayjs.duration(timePlayed.value, 'seconds')
	const hours = Math.floor(duration.asHours())
	if (hours >= 1) {
		return `${hours} ч.`
	}

	const minutes = Math.floor(duration.asMinutes())
	if (minutes >= 1) {
		return `${minutes} мин.`
	}

	const seconds = Math.floor(duration.asSeconds())
	return `${seconds} сек.`
})

onUnmounted(() => {
	unlistenProcesses()
	unlistenProfiles()
	unlistenBackups()
})
</script>

<style scoped lang="scss">
.blockera-instance {
	animation: instance-appear 150ms ease-out;
}

.instance-shell .shell-block,
.local-section-skeleton span {
	background: rgba(255, 255, 255, 0.045);
	border: 1px solid rgba(255, 255, 255, 0.06);
}

.instance-shell .instance-hero {
	min-height: 150px;
}

.instance-shell .instance-health-strip {
	min-height: 76px;
}

.instance-shell .instance-content-card {
	min-height: 460px;
}

.instance-shell .instance-quick-panel {
	min-height: 420px;
}

.local-section-skeleton {
	display: grid;
	gap: 12px;
	padding: 24px;
}

.local-section-skeleton span {
	display: block;
	height: 72px;
	border-radius: 12px;
}

@keyframes instance-appear {
	from {
		opacity: 0;
	}
	to {
		opacity: 1;
	}
}

@media (max-width: 1280px), (max-height: 820px) {
	.blockera-instance {
		padding: 12px 16px 20px;
	}
	.instance-hero {
		padding: 14px;
		gap: 12px;
	}
	.side-cards {
		max-height: calc(100vh - var(--top-bar-height, 4rem) - 16px);
		min-height: 0;
	}
}

@media (prefers-reduced-motion: reduce) {
	.blockera-instance {
		animation: none;
	}
}

.instance-card {
	display: flex;
	flex-direction: column;
	gap: 1rem;
}

Button {
	width: 100%;
}

.button-group {
	display: flex;
	flex-direction: row;
	gap: 0.5rem;
}

.side-cards {
	position: fixed;
	width: 300px;
	display: flex;
	flex-direction: column;

	min-height: calc(100vh - 3.25rem);
	max-height: calc(100vh - 3.25rem);
	overflow-y: auto;
	-ms-overflow-style: none;
	scrollbar-width: none;

	&::-webkit-scrollbar {
		width: 0;
		background: transparent;
	}

	.card {
		min-height: unset;
		margin-bottom: 0;
	}
}

.instance-nav {
	display: flex;
	flex-direction: column;
	align-items: flex-start;
	justify-content: center;
	padding: 1rem;
	gap: 0.5rem;
	background: var(--color-raised-bg);
	height: 100%;
}

.name {
	font-size: 1.25rem;
	color: var(--color-contrast);
	overflow: hidden;
	text-overflow: ellipsis;
}

.metadata {
	text-transform: capitalize;
}

.instance-container {
	display: flex;
	flex-direction: row;
	overflow: auto;
	gap: 1rem;
	min-height: 100%;
	padding: 1rem;
}

.instance-info {
	display: flex;
	flex-direction: column;
	width: 100%;
}

.badge {
	display: flex;
	align-items: center;
	font-weight: bold;
	width: fit-content;
	color: var(--color-orange);
}

.pages-list {
	display: flex;
	flex-direction: column;
	gap: var(--gap-xs);

	.btn {
		font-size: 100%;
		font-weight: 400;
		background: inherit;
		transition: all ease-in-out 0.1s;
		width: 100%;
		color: var(--color-primary);
		box-shadow: none;

		&.router-link-exact-active {
			box-shadow: var(--shadow-inset-lg);
			background: var(--color-button-bg);
			color: var(--color-contrast);
		}

		&:hover {
			background-color: var(--color-button-bg);
			color: var(--color-contrast);
			box-shadow: var(--shadow-inset-lg);
			text-decoration: none;
		}

		svg {
			width: 1.3rem;
			height: 1.3rem;
		}
	}
}

.instance-nav {
	display: flex;
	flex-direction: row;
	align-items: flex-start;
	justify-content: left;
	padding: 1rem;
	gap: 0.5rem;
	height: min-content;
	width: 100%;
}

.instance-button {
	width: fit-content;
}

.actions {
	display: flex;
	flex-direction: column;
	justify-content: flex-start;
	gap: 0.5rem;
}

.content {
	margin: 0 1rem 0.5rem 20rem;
	width: calc(100% - 20rem);
	display: flex;
	flex-direction: column;
	overflow: auto;
}

.stats {
	grid-area: stats;
	display: flex;
	flex-direction: column;
	flex-wrap: wrap;
	gap: var(--gap-md);

	.stat {
		display: flex;
		flex-direction: row;
		align-items: center;
		width: fit-content;
		gap: var(--gap-xs);
		--stat-strong-size: 1.25rem;

		strong {
			font-size: var(--stat-strong-size);
		}

		p {
			margin: 0;
		}

		svg {
			height: var(--stat-strong-size);
			width: var(--stat-strong-size);
		}
	}

	.date {
		margin-top: auto;
	}

	@media screen and (max-width: 750px) {
		flex-direction: row;
		column-gap: var(--gap-md);
		margin-top: var(--gap-xs);
	}

	@media screen and (max-width: 600px) {
		margin-top: 0;

		.stat-label {
			display: none;
		}
	}
}

.blockera-instance {
	min-height: 100%;
	padding: 22px 28px 34px;
	box-sizing: border-box;
	color: #f8f7fc;
	background:
		radial-gradient(circle at 16% -10%, rgba(118, 50, 211, 0.18), transparent 31rem),
		linear-gradient(180deg, #090d16 0%, #0b111b 100%);
}

.instance-hero {
	position: relative;
	padding: 25px;
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 20px;
	background: rgba(21, 27, 39, 0.7);
	border-radius: 12px;
	box-shadow: none;
	overflow: hidden;

	&::after {
		content: '';
		position: absolute;
		width: 360px;
		height: 220px;
		right: -90px;
		top: -100px;
		background: radial-gradient(circle, rgba(151, 63, 241, 0.23), transparent 68%);
		pointer-events: none;
	}
}

.instance-hero-main,
.instance-primary-actions,
.instance-meta,
.instance-health-strip > div,
.instance-quick-panel button {
	display: flex;
	align-items: center;
}
.instance-hero-main {
	min-width: 0;
	gap: 17px;
	position: relative;
	z-index: 1;
}
.instance-identity {
	min-width: 0;
}
.instance-eyebrow {
	color: #c47cff;
	font-size: 10px;
	font-weight: 850;
	letter-spacing: 0.13em;
}
.instance-identity h1 {
	max-width: 620px;
	margin: 5px 0 11px;
	overflow: hidden;
	text-overflow: ellipsis;
	white-space: nowrap;
	font-size: clamp(28px, 3vw, 42px);
	line-height: 1;
}
.instance-meta {
	flex-wrap: wrap;
	column-gap: 18px;
	row-gap: 8px;
}
.instance-meta span {
	display: inline-flex;
	align-items: center;
	gap: 6px;
	color: #c4c7d0;
	font-size: 12px;
}
.instance-meta svg {
	width: 14px;
	height: 14px;
	color: #be72ff;
}
.instance-primary-actions {
	position: relative;
	z-index: 1;
	gap: 9px;
}
.instance-play,
.instance-icon-action {
	width: auto !important;
	height: 46px;
	display: inline-flex;
	align-items: center;
	justify-content: center;
	gap: 9px;
	color: white;
	border: 1px solid transparent;
	border-radius: 12px;
	cursor: pointer;
	transition:
		transform 170ms ease,
		filter 170ms ease,
		border-color 170ms ease;
}
.instance-play {
	min-width: 154px;
	padding: 0 21px;
	background: #7535d5;
	font-size: 15px;
	font-weight: 800;
	box-shadow: none;
}
.instance-play.stop {
	background: #b91c4c;
}
.instance-play.repair {
	background: #7535d5;
}
.instance-icon-action {
	width: 46px !important;
	padding: 0;
	background: rgba(255, 255, 255, 0.055);
}
.instance-play:hover:not(:disabled),
.instance-icon-action:hover {
	transform: translateY(-1px);
	filter: brightness(1.12);
}
.instance-play:disabled {
	opacity: 0.58;
	cursor: wait;
}
.instance-play svg,
.instance-icon-action svg {
	width: 19px;
	height: 19px;
}

.instance-health-strip {
	margin: 13px 0;
	display: grid;
	grid-template-columns: repeat(4, minmax(0, 1fr));
	background: rgba(16, 22, 33, 0.42);
	border-block: 1px solid rgba(255, 255, 255, 0.1);
	overflow: hidden;
}
.instance-health-strip > div {
	min-width: 0;
	gap: 10px;
	padding: 14px 16px;
	border-right: 1px solid rgba(255, 255, 255, 0.065);
}
.instance-health-strip > div:last-child {
	border-right: 0;
}
.instance-health-strip svg {
	width: 19px;
	color: #af63f6;
}
.instance-health-strip span:not(.health-dot) {
	min-width: 0;
	display: flex;
	flex-direction: column;
}
.instance-health-strip small {
	color: #777e8e;
	font-size: 9px;
	font-weight: 800;
	letter-spacing: 0.11em;
}
.instance-health-strip strong {
	margin-top: 2px;
	overflow: hidden;
	text-overflow: ellipsis;
	white-space: nowrap;
	font-size: 12px;
}
.health-dot {
	width: 10px;
	height: 10px;
	border-radius: 999px;
	box-shadow: 0 0 12px currentColor;
}
.health-dot.success {
	color: #55d489;
	background: currentColor;
}
.health-dot.warning {
	color: #f0b45d;
	background: currentColor;
}
.health-dot.danger {
	color: #ff6688;
	background: currentColor;
}

.instance-layout {
	display: grid;
	grid-template-columns: minmax(0, 1fr) 268px;
	gap: 13px;
	align-items: start;
}
.instance-content-card,
.instance-quick-panel {
	background: rgba(14, 20, 30, 0.58);
	border-top: 1px solid rgba(255, 255, 255, 0.12);
}
.instance-content-card {
	min-width: 0;
	padding: 0 18px 18px;
	overflow: hidden;
}
.instance-tabs {
	margin: 0 -18px 18px;
	padding: 0 18px;
	display: flex;
	gap: 6px;
	border-bottom: 1px solid rgba(255, 255, 255, 0.07);
	background: rgba(4, 7, 13, 0.22);
}
.instance-tabs a,
.instance-tabs button {
	position: relative;
	width: auto;
	min-width: 0;
	margin-block: 0;
	padding: 16px 14px 14px;
	border: 1px solid transparent;
	border-radius: 0;
	background: transparent;
	color: #8f96a5;
	text-decoration: none;
	font-size: 13px;
	font-weight: 750;
	box-shadow: none;
	cursor: pointer;
}
.instance-tabs a:hover,
.instance-tabs button:hover,
.instance-tabs button:focus-visible {
	background: rgba(255, 255, 255, 0.055);
	color: #f7eeff;
}
.instance-tabs a.router-link-exact-active {
	color: #f7eeff;
	background: transparent;
	border-color: transparent;
	box-shadow: inset 0 -2px 0 #a94fff;
}
.instance-tabs a.router-link-exact-active::after {
	display: none;
}
.instance-quick-panel {
	padding: 14px;
	display: flex;
	flex-direction: column;
	gap: 6px;
}
.quick-panel-heading {
	padding: 5px 5px 10px;
	display: flex;
	flex-direction: column;
}
.quick-panel-heading span {
	color: #aa65ed;
	font-size: 9px;
	font-weight: 850;
	letter-spacing: 0.13em;
}
.quick-panel-heading strong {
	margin-top: 2px;
	font-size: 16px;
}
.instance-quick-panel button {
	width: 100%;
	padding: 10px;
	gap: 10px;
	color: #eef0f5;
	text-align: left;
	background: transparent;
	border: 1px solid transparent;
	border-radius: 11px;
	cursor: pointer;
	transition:
		background 160ms ease,
		border-color 160ms ease;
}
.instance-quick-panel button:hover {
	background: rgba(149, 72, 231, 0.12);
}
.instance-quick-panel button > svg {
	width: 18px;
	color: #a95af2;
}
.instance-quick-panel button span {
	min-width: 0;
	display: flex;
	flex-direction: column;
}
.instance-quick-panel button strong {
	font-size: 12px;
}
.instance-quick-panel button small {
	margin-top: 2px;
	overflow: hidden;
	text-overflow: ellipsis;
	white-space: nowrap;
	color: #868d9c;
	font-size: 10px;
}
.instance-quick-panel .quick-repair {
	margin-top: 5px;
	color: #e8d2ff;
	background: rgba(139, 59, 218, 0.1);
	border-color: transparent;
}
.instance-quick-panel .backup-toggle {
	margin-top: 5px;
}
.toggle-indicator {
	width: 30px;
	height: 17px;
	flex: 0 0 auto;
	position: relative;
	background: #313746;
	border-radius: 999px;
	transition: background 160ms ease;
}
.toggle-indicator::after {
	content: '';
	position: absolute;
	width: 11px;
	height: 11px;
	left: 3px;
	top: 3px;
	background: #a4a9b5;
	border-radius: 50%;
	transition:
		transform 160ms ease,
		background 160ms ease;
}
.toggle-indicator.enabled {
	background: rgba(151, 65, 238, 0.58);
}
.toggle-indicator.enabled::after {
	transform: translateX(13px);
	background: #e8cfff;
}

@media (max-width: 1120px) {
	.instance-hero {
		align-items: flex-start;
		flex-direction: column;
	}
	.instance-health-strip {
		grid-template-columns: repeat(2, 1fr);
	}
	.instance-layout {
		grid-template-columns: 1fr;
	}
	.instance-quick-panel {
		display: grid;
		grid-template-columns: repeat(2, 1fr);
	}
	.quick-panel-heading {
		grid-column: 1 / -1;
	}
}

@media (max-width: 720px) {
	.blockera-instance {
		padding: 14px;
	}
	.instance-hero-main {
		align-items: flex-start;
	}
	.instance-health-strip {
		grid-template-columns: 1fr;
	}
	.instance-health-strip > div {
		border-right: 0;
		border-bottom: 1px solid rgba(255, 255, 255, 0.065);
	}
	.instance-quick-panel {
		grid-template-columns: 1fr;
	}
}

@media (prefers-reduced-motion: reduce) {
	.instance-play,
	.instance-icon-action,
	.instance-quick-panel button {
		transition-duration: 1ms !important;
	}
}
</style>
