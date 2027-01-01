<script setup lang="ts">
import { launcherMessage } from '@/helpers/launcher-language'
import {
	BlockEraLogo,
	ChangeSkinIcon,
	CheckCircleIcon,
	ChevronRightIcon,
	DownloadIcon,
	EditIcon,
	FolderOpenIcon,
	GameIcon,
	ImageIcon,
	PackageIcon,
	PaletteIcon,
	PlayIcon,
	PlusIcon,
	SettingsIcon,
	SpinnerIcon,
	StopCircleIcon,
	WorldIcon,
	WrenchIcon,
} from '@modrinth/assets'
import { injectNotificationManager, SkinPreviewRenderer, useRelativeTime } from '@modrinth/ui'
import { computed, inject, onMounted, onUnmounted, type Ref, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import steveSkin from '@/assets/skins/steve.png'
import BackgroundPicker from '@/components/ui/BackgroundPicker.vue'
import ContextMenu from '@/components/ui/ContextMenu.vue'
import { trackEvent } from '@/helpers/analytics'
import { get_default_user, users } from '@/helpers/auth'
import { scrollCarouselWithWheel } from '@/helpers/carousel-wheel.js'
import { loading_listener, process_listener, profile_listener } from '@/helpers/events'
import {
	BACKGROUND_CHANGED_EVENT,
	homeBackgroundFor,
	instanceBackgroundFor,
} from '@/helpers/instance-backgrounds'
import { executeInstalledInstanceAction } from '@/helpers/instance-launch'
import { get_by_profile_path } from '@/helpers/process'
import { finish_install, kill, list, run } from '@/helpers/profile.js'
import { get_available_skins, get_normalized_skin_texture, type Skin } from '@/helpers/skins'
import { progress_bars_list } from '@/helpers/state.js'
import type { GameInstance } from '@/helpers/types'
import { openProfileFolder } from '@/helpers/utils'
import { useBreadcrumbs } from '@/store/breadcrumbs'
import { handleSevereError } from '@/store/error.js'
import { useSelectedInstance } from '@/store/selected-instance'

type LoadingBar = {
	id?: string
	title?: string
	message?: string
	current?: number
	total?: number
	bar_type?: {
		type?: string
		version?: number
		profile_path?: string
		pack_name?: string
	}
}

const { handleError } = injectNotificationManager()
const route = useRoute()
const router = useRouter()
const breadcrumbs = useBreadcrumbs()
const selectedInstanceStore = useSelectedInstance()
const accountRevision = inject<Ref<number>>('accountRevision', ref(0))
const openInstanceCreationModal = inject<() => void>('openInstanceCreationModal')

breadcrumbs.setRootContext({ name: 'Home', link: route.path })

const instances = ref<GameInstance[]>([])
const selectedPath = ref(localStorage.getItem('blockera-selected-instance') ?? '')
const playing = ref(false)
const actionPending = ref(false)
const installingPaths = ref(new Set<string>())
const loadingBars = ref<LoadingBar[]>([])
const instanceFolderMenu = ref<InstanceType<typeof ContextMenu> | null>(null)
const activeSkin = ref<Skin | null>(null)
const skinTexture = ref(steveSkin)
const playerName = ref('')
const backgroundRevision = ref(0)

const selectedInstance = computed(() => {
	return (
		instances.value.find((instance) => instance.path === selectedPath.value) ?? instances.value[0]
	)
})

const installed = computed(() => selectedInstance.value?.install_stage === 'installed')
const installing = computed(() =>
	selectedInstance.value
		? installingPaths.value.has(selectedInstance.value.path) ||
			selectedInstance.value.install_stage.includes('installing')
		: false,
)

const primaryActionLabel = computed(() => {
	if (actionPending.value) return launcherMessage('blockera.localized.f440b52bcf7a')
	if (installing.value) return launcherMessage('blockera.localized.ede8ef97ce33')
	if (playing.value) return launcherMessage('blockera.ui.9e253470c876')
	if (!installed.value) return launcherMessage('blockera.localized.2e0b67fa0538')
	return launcherMessage('blockera.ui.5d12bd53552c')
})

const loaderLabel = computed(() => {
	const loader = selectedInstance.value?.loader
	if (!loader) return 'Vanilla'
	return loader.charAt(0).toUpperCase() + loader.slice(1)
})

const selectedDescription = computed(() => {
	if (!selectedInstance.value) return ''
	if (selectedInstance.value.linked_data) {
		return launcherMessage('blockera.localized.492df435a8c2')
	}
	return launcherMessage('blockera.localized.e6b28902dba2')
})

const activeDownloads = computed(() =>
	loadingBars.value.map((bar) => {
		const total = Number(bar.total ?? 0)
		const current = Number(bar.current ?? 0)
		const progress = total > 0 ? Math.min(100, Math.max(0, Math.round((current / total) * 100))) : 0
		let title =
			bar.title ||
			bar.bar_type?.pack_name ||
			bar.bar_type?.profile_path ||
			launcherMessage('blockera.localized.9b4592f9ae45')
		if (bar.bar_type?.type === 'java_download') title = `Java ${bar.bar_type.version ?? ''}`.trim()
		return { ...bar, title, progress }
	}),
)

const formatRelativeTime = useRelativeTime()
const lastPlayedText = computed(() => {
	if (!selectedInstance.value?.last_played)
		return launcherMessage('blockera.localized.c7c207c250ab')
	return formatRelativeTime(selectedInstance.value.last_played)
})

watch(
	selectedInstance,
	async (instance) => {
		if (!instance) return
		selectedPath.value = instance.path
		selectedInstanceStore.setSelectedInstance(instance.path)
		await refreshPlaying()
	},
	{ immediate: true },
)

async function fetchInstances() {
	instances.value = (await list().catch(handleError)) ?? []
	if (!instances.value.some((instance) => instance.path === selectedPath.value)) {
		selectedPath.value = instances.value[0]?.path ?? ''
	}
}

async function refreshPlaying() {
	if (!selectedInstance.value) {
		playing.value = false
		return
	}
	const path = selectedInstance.value.path
	const processes = (await get_by_profile_path(path).catch(handleError)) ?? []
	if (selectedInstance.value?.path === path) playing.value = processes.length > 0
}

function isGameLoadingBar(value: unknown): value is LoadingBar {
	if (!value || typeof value !== 'object') return false
	if (!('bar_type' in value) || value.bar_type === undefined) return true
	const kind = value.bar_type
	return (
		!!kind && typeof kind === 'object' && (!('type' in kind) || kind.type !== 'launcher_update')
	)
}

async function refreshDownloads() {
	const bars = (await progress_bars_list().catch(handleError)) ?? {}
	loadingBars.value = Object.values(bars).filter(isGameLoadingBar)
}

async function refreshPlayerLook() {
	try {
		const [defaultUserId, availableUsers] = await Promise.all([get_default_user(), users()])
		const currentUser = availableUsers.find((user) => user.profile.id === defaultUserId)
		playerName.value = currentUser?.profile?.name ?? ''
	} catch (error) {
		console.warn('Не удалось загрузить имя игрока для главной страницы.', error)
	}

	try {
		const availableSkins = await get_available_skins()
		activeSkin.value = availableSkins.find((skin) => skin.is_equipped) ?? null
		skinTexture.value = activeSkin.value
			? await get_normalized_skin_texture(activeSkin.value)
			: steveSkin
	} catch (error) {
		console.warn('Не удалось загрузить скин для главной страницы.', error)
	}
}

watch(accountRevision, () => void refreshPlayerLook())

function selectInstance(instance: GameInstance) {
	selectedPath.value = instance.path
}

function openInstanceFolderMenu(event: MouseEvent, instance: GameInstance) {
	selectInstance(instance)
	instanceFolderMenu.value?.showMenu(event, instance, [
		{ name: 'settings' },
		{ name: 'content' },
		{ name: 'export' },
		{ name: 'repair' },
		{ type: 'divider' },
		{ name: 'root' },
		{ type: 'divider' },
		{ name: 'mods' },
		{ name: 'resource_packs' },
		{ name: 'shader_packs' },
		{ name: 'saves' },
	])
}

async function handleFolderMenu({ item, option }: { item: GameInstance; option: string }) {
	if (option === 'settings' || option === 'export') {
		await router.push({
			path: `/instance/${encodeURIComponent(item.path)}`,
			query: { action: option },
		})
		return
	}
	if (option === 'content') {
		await router.push(`/instance/${encodeURIComponent(item.path)}`)
		return
	}
	if (option === 'repair') {
		await finish_install(item).catch(handleError)
		return
	}
	await openProfileFolder(item.path, option).catch(handleError)
}

async function runPrimaryAction() {
	if (selectedInstance.value) await executePrimaryAction(selectedInstance.value)
}

async function launchCard(instance: GameInstance) {
	selectInstance(instance)
	await executePrimaryAction(instance, true)
}

async function executePrimaryAction(instance: GameInstance, launchOnly = false) {
	if (actionPending.value || installingPaths.value.has(instance.path)) return
	if (instance.install_stage.includes('installing')) return

	if (instance.install_stage !== 'installed') {
		installingPaths.value = new Set(installingPaths.value).add(instance.path)
		void finish_install(instance)
			.then(async () => {
				if (launchOnly)
					await executeInstalledInstanceAction(instance.path, true, {
						processes: get_by_profile_path,
						run,
						kill,
					})
			})
			.catch((error) => handleSevereError(error, { profilePath: instance.path }))
			.finally(async () => {
				const nextInstallingPaths = new Set(installingPaths.value)
				nextInstallingPaths.delete(instance.path)
				installingPaths.value = nextInstallingPaths
				await Promise.allSettled([fetchInstances(), refreshPlaying(), refreshDownloads()])
			})
		await refreshDownloads()
		return
	}

	actionPending.value = true
	try {
		const result = await executeInstalledInstanceAction(instance.path, launchOnly, {
			processes: get_by_profile_path,
			run,
			kill,
		})
		if (result === 'already-running') return
		if (result === 'stopped' && selectedInstance.value?.path === instance.path)
			playing.value = false
		trackEvent(result === 'stopped' ? 'InstanceStop' : 'InstancePlay', {
			loader: instance.loader,
			game_version: instance.game_version,
			source: launchOnly ? 'CinematicHomeCard' : 'CinematicHome',
		})
	} catch (error) {
		handleSevereError(error, { profilePath: instance.path })
	} finally {
		actionPending.value = false
		await Promise.allSettled([fetchInstances(), refreshPlaying(), refreshDownloads()])
	}
}

async function openSelectedInstance() {
	if (!selectedInstance.value) return
	await router.push(`/instance/${encodeURIComponent(selectedInstance.value.path)}`)
}

function instanceBackground(path: string) {
	return backgroundRevision.value >= 0 ? instanceBackgroundFor(path) : ''
}

function homeBackground(path: string) {
	return backgroundRevision.value >= 0 ? homeBackgroundFor(path) : ''
}

function refreshBackground() {
	backgroundRevision.value += 1
}

await Promise.all([fetchInstances(), refreshDownloads()])
await refreshPlaying()
void refreshPlayerLook()

const unlistenProfile = await profile_listener(async () => {
	await fetchInstances()
})
const unlistenProcess = await process_listener(async () => {
	await refreshPlaying()
})
const unlistenLoading = await loading_listener(async () => {
	await refreshDownloads()
})

onMounted(() => window.addEventListener(BACKGROUND_CHANGED_EVENT, refreshBackground))

onUnmounted(() => {
	window.removeEventListener(BACKGROUND_CHANGED_EVENT, refreshBackground)
	unlistenProfile()
	unlistenProcess()
	unlistenLoading()
})
</script>

<template>
	<main
		class="cinematic-home"
		:style="{ '--cinematic-hero': `url(${homeBackground(selectedInstance?.path ?? 'blockera')})` }"
	>
		<div class="cinematic-scene" aria-hidden="true"></div>
		<div class="cinematic-shade" aria-hidden="true"></div>
		<BackgroundPicker class="home-background-picker" scope="home" compact />

		<section v-if="selectedInstance" class="hero-content" aria-labelledby="selected-instance-title">
			<div class="hero-copy">
				<p class="eyebrow">{{ $t('blockera.localized.bbe716c14000') }}</p>
				<div class="title-row">
					<h1 id="selected-instance-title">{{ selectedInstance.name }}</h1>
					<button
						v-tooltip="$t('blockera.localized.5c97ffd8cd4d')"
						class="icon-action"
						@click="openSelectedInstance"
					>
						<EditIcon />
					</button>
				</div>
				<p class="hero-description">{{ selectedDescription }}</p>
				<div class="instance-meta" :aria-label="$t('blockera.localized.aa54ccd8a5b1')">
					<span><GameIcon /> {{ selectedInstance.game_version }}</span>
					<span><WrenchIcon /> {{ loaderLabel }}</span>
					<span :class="{ installed }">
						<CheckCircleIcon v-if="installed" />
						<DownloadIcon v-else />
						{{
							installed
								? $t('blockera.localized.11c5a1b8fd12')
								: $t('blockera.localized.d63259e5a0a9')
						}}
					</span>
				</div>
				<button
					class="play-button"
					:class="{ danger: playing }"
					:disabled="actionPending || installing"
					@click="runPrimaryAction"
				>
					<span>{{ primaryActionLabel }}</span>
					<SpinnerIcon v-if="actionPending" class="spin" />
					<DownloadIcon v-else-if="installing" />
					<StopCircleIcon v-else-if="playing" />
					<DownloadIcon v-else-if="!installed" />
					<PlayIcon v-else />
				</button>
			</div>

			<div class="character-column">
				<a
					class="home-support-card"
					href="https://boosty.to/blockera/donate"
					target="_blank"
					rel="noopener noreferrer"
				>
					<BlockEraLogo aria-hidden="true" />
					<span>
						<small>{{ $t('blockera.localized.a0a0f5bdb9b5') }}</small>
						<strong>{{ $t('blockera.localized.46501c6d59ea') }}</strong>
					</span>
					<b>Boosty</b>
				</a>
				<aside class="character-hud" :aria-label="$t('blockera.localized.c95c402ea7a3')">
					<div class="character-hud-top">
						<div>
							<span>{{ $t('blockera.localized.39a1dfe2911f') }}</span>
							<strong>{{ playerName || $t('blockera.localized.26bd901bc39c') }}</strong>
						</div>
						<button
							v-tooltip="$t('blockera.localized.bb48de1ef2e1')"
							:aria-label="$t('blockera.localized.bb48de1ef2e1')"
							@click="router.push('/skins')"
						>
							<ChangeSkinIcon />
						</button>
					</div>
					<div class="character-stage">
						<SkinPreviewRenderer
							:texture-src="skinTexture"
							:variant="activeSkin?.variant ?? 'CLASSIC'"
							:initial-rotation="Math.PI / 7"
							:scale="1.16"
							:fov="34"
							:hint="null"
						/>
					</div>
					<div class="hud-status">
						<div v-if="activeDownloads.length" class="activity-body">
							<div class="activity-row">
								<strong>{{ activeDownloads[0].title }}</strong>
								<span>{{ activeDownloads[0].progress }}%</span>
							</div>
							<div class="progress-track">
								<span :style="{ transform: `scaleX(${activeDownloads[0].progress / 100})` }"></span>
							</div>
						</div>
						<template v-else>
							<span class="status-dot" :class="{ active: playing }"></span>
							<div>
								<strong>{{
									playing
										? $t('blockera.home.running', { name: selectedInstance.name })
										: $t('blockera.localized.0ed7e603e8c1')
								}}</strong>
								<small>{{
									playing
										? $t('blockera.localized.6389e0e600d0')
										: $t('blockera.home.last-launch', { time: lastPlayedText })
								}}</small>
							</div>
						</template>
					</div>
				</aside>
			</div>
		</section>

		<section v-else class="empty-home">
			<p class="eyebrow">{{ $t('blockera.localized.0139615b45a6') }}</p>
			<h1>{{ $t('blockera.localized.1ee2ea7931b0') }}</h1>
			<p>
				{{ $t('blockera.localized.ff3b58fb6d63') }}
			</p>
			<button class="play-button" @click="openInstanceCreationModal?.()">
				<span>{{ $t('blockera.ui.448e244903a8') }}</span>
				<ChevronRightIcon />
			</button>
		</section>

		<section class="instance-dock" aria-labelledby="instance-dock-title">
			<div class="dock-heading">
				<h2 id="instance-dock-title">{{ $t('blockera.localized.ffbcc7485f2a') }}</h2>
				<button @click="router.push('/library')">
					{{ $t('blockera.localized.d3a274f90fa3') }} <ChevronRightIcon />
				</button>
			</div>
			<div class="instance-carousel" @wheel="scrollCarouselWithWheel">
				<button
					v-for="instance in instances"
					:key="instance.path"
					class="instance-card"
					:class="{ selected: instance.path === selectedInstance?.path }"
					@click="selectInstance(instance)"
					@dblclick.prevent="launchCard(instance)"
					@keydown.enter.prevent="launchCard(instance)"
					@contextmenu.prevent.stop="openInstanceFolderMenu($event, instance)"
				>
					<span
						class="card-image"
						:style="{ backgroundImage: `url(${instanceBackground(instance.path)})` }"
					></span>
					<span class="card-shade"></span>
					<span class="card-copy">
						<strong>{{ instance.name }}</strong>
						<small>{{ instance.game_version }} · {{ instance.loader }}</small>
					</span>
					<CheckCircleIcon v-if="instance.path === selectedInstance?.path" class="selected-check" />
				</button>
				<button
					class="instance-create-card"
					:aria-label="$t('blockera.ui.448e244903a8')"
					@click="openInstanceCreationModal?.()"
				>
					<PlusIcon aria-hidden="true" />
					<span>{{ $t('blockera.localized.6e157c5da441') }}</span>
				</button>
			</div>
		</section>

		<ContextMenu ref="instanceFolderMenu" @option-clicked="handleFolderMenu">
			<template #settings><SettingsIcon /> {{ $t('blockera.localized.29178a29ccf9') }}</template>
			<template #content><PackageIcon /> {{ $t('blockera.localized.331f1a6c3d2e') }}</template>
			<template #export><PackageIcon /> {{ $t('blockera.ui.565c7f6f9c1a') }}</template>
			<template #repair><WrenchIcon /> {{ $t('blockera.localized.e6619b65c69f') }}</template>
			<template #root><FolderOpenIcon /> {{ $t('blockera.localized.fc77ac72f676') }}</template>
			<template #mods><PackageIcon /> {{ $t('blockera.ui.cc459f63a7ae') }}</template>
			<template #resource_packs><ImageIcon /> {{ $t('blockera.ui.5aa8824d5c30') }}</template>
			<template #shader_packs><PaletteIcon /> {{ $t('blockera.ui.92973587e76f') }}</template>
			<template #saves><WorldIcon /> {{ $t('blockera.localized.8e4d9728828a') }}</template>
		</ContextMenu>
	</main>
</template>

<style scoped lang="scss">
.cinematic-home {
	position: relative;
	isolation: isolate;
	display: grid;
	grid-template-rows: minmax(0, 1fr) auto;
	gap: 1rem;
	width: 100%;
	max-width: 100%;
	min-width: 0;
	height: 100%;
	min-height: 0;
	overflow: hidden;
	box-sizing: border-box;
	padding: 0 clamp(2.25rem, 3.1vw, 3.75rem) 1.25rem;
	background: #050912;
	color: #f8fafc;
	--purple: #8b3dff;
	--purple-bright: #a855f7;
	--smooth: cubic-bezier(0.22, 1, 0.36, 1);
}

.cinematic-scene,
.cinematic-shade {
	position: absolute;
	inset: 0;
	pointer-events: none;
}

.home-background-picker {
	position: absolute;
	z-index: 8;
	top: 1.25rem;
	left: clamp(2.25rem, 3.1vw, 3.75rem);
	right: clamp(2.25rem, 3.1vw, 3.75rem);
	bottom: 1rem;
}

.cinematic-scene {
	z-index: -3;
	background-image: var(--cinematic-hero);
	background-size: cover;
	background-position: center center;
	background-repeat: no-repeat;
	filter: saturate(0.92) contrast(1.06) brightness(0.78);
	transform: none;
	transition:
		transform 600ms var(--smooth),
		filter 600ms var(--smooth);
}

.cinematic-shade {
	z-index: -2;
	background:
		linear-gradient(
			180deg,
			rgba(4, 7, 13, 0.12) 0%,
			rgba(4, 8, 15, 0.04) 34%,
			rgba(4, 8, 15, 0.95) 84%,
			#050912 100%
		),
		linear-gradient(
			90deg,
			rgba(2, 6, 13, 0.84) 0%,
			rgba(3, 7, 14, 0.38) 34%,
			transparent 66%,
			rgba(2, 6, 13, 0.22) 100%
		);
}

.hero-content {
	position: relative;
	align-self: end;
	display: grid;
	grid-template-columns: minmax(0, 1fr) minmax(19rem, 23rem);
	align-items: flex-end;
	gap: clamp(1.5rem, 3vw, 3rem);
	width: 100%;
	max-width: 1960px;
	min-width: 0;
	margin-inline: auto;
}

.hero-copy {
	width: auto;
	min-width: 0;
}

.eyebrow {
	margin: 0 0 0.65rem;
	color: #c084fc;
	font-size: 0.72rem;
	font-weight: 750;
	letter-spacing: 0.04em;
}

.title-row {
	display: block;
	min-width: 0;
}

.title-row h1,
.empty-home h1 {
	margin: 0;
	font-size: clamp(2.6rem, 4.3vw, 4.1rem);
	font-weight: 700;
	letter-spacing: -0.025em;
	line-height: 0.98;
	text-shadow: 0 4px 22px rgba(0, 0, 0, 0.35);
}

.title-row h1 {
	display: inline;
	overflow-wrap: anywhere;
}

.icon-action {
	display: inline-grid;
	place-items: center;
	width: 2.8rem;
	min-width: 2.8rem;
	height: 2.8rem;
	min-height: 2.8rem;
	flex: 0 0 2.8rem;
	margin-left: 1.1rem;
	padding: 0;
	border: 1px solid transparent;
	border-radius: 0.55rem;
	background: transparent;
	color: #d8b4fe;
	box-shadow: none;
	cursor: pointer;
	vertical-align: 0.28em;
	transition:
		transform 180ms var(--smooth),
		background-color 180ms ease;
}

.icon-action:hover {
	transform: translateY(-2px);
	background: rgba(255, 255, 255, 0.08);
}

.icon-action svg {
	width: 1.15rem;
}

.hero-description,
.empty-home > p:not(.eyebrow) {
	max-width: 35rem;
	margin: 0.85rem 0 0;
	color: rgba(226, 232, 240, 0.84);
	font-size: 0.98rem;
	line-height: 1.48;
	text-shadow: 0 2px 12px rgba(0, 0, 0, 0.5);
}

.instance-meta {
	display: flex;
	flex-wrap: wrap;
	column-gap: 1.15rem;
	row-gap: 0.45rem;
	margin-top: 0.9rem;
}

.instance-meta span {
	display: inline-flex;
	align-items: center;
	gap: 0.4rem;
	color: rgba(226, 232, 240, 0.9);
	font-size: 0.78rem;
	text-shadow: 0 1px 8px rgba(0, 0, 0, 0.7);
}

.instance-meta span.installed {
	color: #d8b4fe;
}

.instance-meta svg {
	width: 1rem;
	height: 1rem;
	color: #c084fc;
}

.play-button {
	display: flex;
	align-items: center;
	justify-content: center;
	gap: 2.5rem;
	min-width: 15.7rem;
	height: 4rem;
	margin-top: 1rem;
	padding: 0 2rem;
	border: 1px solid transparent;
	border-radius: 0.55rem;
	background: #7535d5;
	color: white;
	box-shadow: 0 8px 20px rgba(24, 10, 48, 0.22);
	font: inherit;
	font-size: 1.28rem;
	font-weight: 750;
	cursor: pointer;
	transition:
		transform 180ms var(--smooth),
		filter 180ms ease,
		box-shadow 180ms ease;
}

.play-button:hover:not(:disabled) {
	transform: translateY(-2px);
	filter: brightness(1.08);
	box-shadow: 0 10px 24px rgba(24, 10, 48, 0.3);
}

.play-button:active:not(:disabled) {
	transform: translateY(0) scale(0.985);
}

.play-button:disabled {
	cursor: wait;
	opacity: 0.78;
}

.play-button.danger {
	background: #b91c1c;
}

.play-button svg {
	width: 1.35rem;
	height: 1.35rem;
}

.spin {
	animation: spin 900ms linear infinite;
}

.character-column {
	display: flex;
	width: 100%;
	max-width: 100%;
	min-width: 0;
	flex: 0 0 auto;
	flex-direction: column;
	justify-self: end;
	gap: 0.8rem;
}

.home-support-card {
	display: grid;
	grid-template-columns: auto minmax(0, 1fr) auto;
	align-items: center;
	gap: 0.8rem;
	width: 100%;
	box-sizing: border-box;
	min-height: 4rem;
	padding: 0.8rem 1rem;
	border: 1px solid transparent;
	border-radius: 0.8rem;
	background: rgba(69, 32, 117, 0.82);
	box-shadow: none;
	color: white;
	text-decoration: none;
	backdrop-filter: blur(16px);
	transition:
		transform 180ms var(--smooth),
		filter 180ms ease,
		background-color 180ms ease;
}

.home-support-card:hover {
	transform: translateY(-2px);
	filter: brightness(1.08);
}

.home-support-card > svg {
	width: 2.15rem;
	height: 2.15rem;
	color: #e9d5ff;
}

.home-support-card > span {
	display: flex;
	min-width: 0;
	flex-direction: column;
	gap: 0.18rem;
}

.home-support-card small {
	color: rgba(233, 213, 255, 0.68);
	font-size: 0.68rem;
	font-weight: 600;
	letter-spacing: 0.08em;
}

.home-support-card strong {
	font-size: 0.85rem;
	font-weight: 600;
	line-height: 1.35;
	overflow-wrap: anywhere;
}

.home-support-card b {
	padding: 0.48rem 0.62rem;
	border-radius: 0.5rem;
	background: #f15f2c;
	font-size: 0.68rem;
}

.character-hud {
	position: relative;
	width: 100%;
	height: clamp(13rem, 31vh, 20rem);
	min-height: 0;
	overflow: hidden;
	padding: 1.05rem 1.15rem;
	border: 1px solid transparent;
	border-radius: 0.85rem;
	background:
		radial-gradient(circle at 50% 38%, rgba(147, 51, 234, 0.2), transparent 54%),
		linear-gradient(180deg, rgba(8, 11, 22, 0.52), rgba(6, 10, 18, 0.88));
	box-shadow: none;
	backdrop-filter: blur(18px);
}

.character-hud::after {
	position: absolute;
	inset: 0;
	background: linear-gradient(180deg, transparent 52%, rgba(3, 7, 14, 0.76) 100%);
	pointer-events: none;
	content: '';
}

.character-hud-top {
	position: relative;
	z-index: 3;
	display: flex;
	align-items: flex-start;
	justify-content: space-between;
}

.character-hud-top > div {
	display: flex;
	flex-direction: column;
	gap: 0.2rem;
}

.character-hud-top span {
	color: rgba(226, 232, 240, 0.62);
	font-size: 0.64rem;
	font-weight: 700;
	letter-spacing: 0.1em;
}

.character-hud-top strong {
	font-size: 0.92rem;
}

.character-hud-top button {
	display: grid;
	place-items: center;
	width: 2.65rem;
	height: 2.65rem;
	padding: 0;
	border: 1px solid transparent;
	border-radius: 0.65rem;
	background: rgba(255, 255, 255, 0.06);
	box-shadow: none;
	color: #e9d5ff;
	cursor: pointer;
	transition:
		transform 180ms var(--smooth),
		background-color 180ms ease;
}

.character-hud-top button:hover {
	transform: translateY(-2px);
	background: rgba(255, 255, 255, 0.12);
}

.character-hud-top svg {
	width: 1.3rem;
	height: 1.3rem;
}

.character-stage {
	position: absolute;
	z-index: 1;
	inset: 1.5rem 0 2.5rem;
}

.hud-status {
	position: absolute;
	z-index: 3;
	right: 1rem;
	bottom: 0.9rem;
	left: 1rem;
	display: flex;
	align-items: center;
	gap: 0.65rem;
	min-height: 2.8rem;
	padding: 0.65rem 0.75rem;
	border-top: 1px solid rgba(255, 255, 255, 0.14);
	background: rgba(5, 8, 15, 0.28);
}

.hud-status > div:not(.activity-body) {
	display: flex;
	min-width: 0;
	flex-direction: column;
}

.hud-status strong {
	font-size: 0.75rem;
}

.hud-status small {
	margin-top: 0.12rem;
	color: rgba(203, 213, 225, 0.66);
	font-size: 0.62rem;
}

.activity-row {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 1rem;
}

.status-dot {
	flex: 0 0 auto;
	width: 0.48rem;
	height: 0.48rem;
	border-radius: 999px;
	background: #64748b;
}

.status-dot.active {
	background: #a855f7;
	box-shadow: 0 0 12px #a855f7;
}

.activity-body {
	width: 100%;
	min-width: 0;
}

.activity-body strong {
	display: block;
	overflow: hidden;
	font-size: 0.78rem;
	font-weight: 650;
	text-overflow: ellipsis;
	white-space: nowrap;
}

.activity-row span,
.activity-body small {
	color: rgba(203, 213, 225, 0.7);
	font-size: 0.65rem;
}

.activity-body small {
	display: block;
	margin-top: 0.3rem;
	overflow: hidden;
	text-overflow: ellipsis;
	white-space: nowrap;
}

.progress-track {
	height: 0.18rem;
	margin-top: 0.45rem;
	overflow: hidden;
	border-radius: 99px;
	background: rgba(255, 255, 255, 0.12);
}

.progress-track span {
	display: block;
	width: 100%;
	height: 100%;
	border-radius: inherit;
	background: linear-gradient(90deg, #9333ea, #c084fc);
	transform-origin: left center;
	transition: transform 350ms var(--smooth);
}

.instance-dock {
	position: relative;
	z-index: 4;
	width: 100%;
	max-width: 1960px;
	min-width: 0;
	margin-inline: auto;
	padding: 1rem 1.2rem 1.15rem;
	border-top: 1px solid rgba(255, 255, 255, 0.16);
	background: rgba(5, 10, 18, 0.62);
}

.dock-heading {
	display: flex;
	align-items: center;
	justify-content: space-between;
	margin-bottom: 0.7rem;
}

.dock-heading h2 {
	margin: 0;
	color: rgba(226, 232, 240, 0.78);
	font-size: 0.72rem;
	font-weight: 700;
	letter-spacing: 0.04em;
}

.dock-heading button {
	display: inline-flex;
	align-items: center;
	gap: 0.3rem;
	padding: 0;
	border: 0;
	background: transparent;
	box-shadow: none;
	color: rgba(203, 213, 225, 0.72);
	font: inherit;
	font-size: 0.72rem;
	cursor: pointer;
}

.dock-heading button:hover {
	color: #e9d5ff;
}

.dock-heading svg {
	width: 0.9rem;
	height: 0.9rem;
}

.instance-carousel {
	display: grid;
	grid-auto-columns: 18.5rem;
	grid-auto-flow: column;
	gap: 0.8rem;
	width: 100%;
	max-width: 100%;
	min-width: 0;
	overflow-x: auto;
	padding: 0.15rem;
	scrollbar-width: thin;
}

.instance-card {
	position: relative;
	display: flex;
	align-items: flex-end;
	min-width: 0;
	height: 7rem;
	overflow: hidden;
	padding: 0.9rem;
	border: 1px solid transparent;
	border-radius: 0.68rem;
	background: #111827;
	box-shadow: none;
	color: white;
	text-align: left;
	cursor: pointer;
	transition:
		transform 180ms var(--smooth),
		border-color 180ms ease,
		box-shadow 180ms ease;
}

.instance-card:hover {
	transform: translateY(-2px);
	border-color: rgba(216, 180, 254, 0.28);
}
.instance-create-card {
	display: flex;
	flex-direction: column;
	align-items: center;
	justify-content: center;
	gap: 0.55rem;
	min-width: 0;
	height: 7rem;
	border: 1px solid rgba(164, 174, 193, 0.28);
	border-radius: 0.68rem;
	background: rgba(17, 24, 39, 0.45);
	color: rgba(203, 213, 225, 0.78);
	font: inherit;
	font-size: 0.76rem;
	cursor: pointer;
	transition:
		border-color 180ms ease,
		background-color 180ms ease,
		color 180ms ease;
}
.instance-create-card svg {
	width: 1.25rem;
	height: 1.25rem;
}
.instance-create-card:hover,
.instance-create-card:focus-visible {
	border-color: rgba(216, 180, 254, 0.55);
	background: rgba(55, 33, 82, 0.42);
	color: #f3e8ff;
}

.instance-card.selected {
	border-color: transparent;
}

.instance-card.selected::after {
	position: absolute;
	z-index: 2;
	right: 0.7rem;
	bottom: 0;
	left: 0.7rem;
	height: 3px;
	background: #a855f7;
	content: '';
}

.card-image,
.card-shade {
	position: absolute;
	inset: 0;
}

.card-image {
	background-position: center center;
	background-size: cover;
	background-repeat: no-repeat;
	filter: saturate(0.86) brightness(0.72);
	transition:
		transform 350ms var(--smooth),
		filter 350ms var(--smooth);
}

.instance-card:hover .card-image,
.instance-card.selected .card-image {
	transform: scale(1.045);
	filter: saturate(1) brightness(0.82);
}

.card-shade {
	background: linear-gradient(
		180deg,
		transparent 18%,
		rgba(3, 7, 13, 0.22) 46%,
		rgba(3, 7, 13, 0.96) 100%
	);
}

.card-copy {
	position: relative;
	z-index: 1;
	display: flex;
	min-width: 0;
	flex-direction: column;
}

.card-copy strong,
.card-copy small {
	overflow: hidden;
	text-overflow: ellipsis;
	white-space: nowrap;
}

.card-copy strong {
	font-size: 0.94rem;
	font-weight: 700;
}

.card-copy small {
	margin-top: 0.18rem;
	color: rgba(203, 213, 225, 0.76);
	font-size: 0.66rem;
	text-transform: capitalize;
}

.selected-check {
	position: absolute;
	z-index: 2;
	top: 0.55rem;
	right: 0.55rem;
	width: 1.45rem;
	height: 1.45rem;
	color: #d8b4fe;
	filter: drop-shadow(0 3px 8px rgba(0, 0, 0, 0.5));
}

.empty-home {
	position: relative;
	align-self: center;
	width: min(38rem, 72vw);
}

@keyframes spin {
	to {
		transform: rotate(360deg);
	}
}

@media (max-width: 960px) {
	.hero-content {
		grid-template-columns: minmax(0, 1fr);
		padding-bottom: 1rem;
	}

	.character-column {
		display: none;
	}

	.hero-copy {
		width: min(42rem, 82vw);
	}

	.instance-card {
		height: 7rem;
	}
}

@media (max-width: 1280px), (max-height: 820px) {
	.cinematic-home {
		gap: 0.55rem;
		padding-inline: 1.5rem;
		padding-bottom: 0.65rem;
	}
	.hero-content {
		gap: 1rem;
		grid-template-columns: minmax(0, 1fr) minmax(15rem, 20rem);
	}
	.title-row h1 {
		font-size: clamp(2rem, 3.2vw, 2.8rem);
	}
	.hero-description {
		margin-top: 0.45rem;
		font-size: 0.85rem;
	}
	.instance-meta {
		margin-top: 0.55rem;
	}
	.play-button {
		height: 3.25rem;
		margin-top: 0.65rem;
		font-size: 1.05rem;
	}
	.character-column {
		gap: 0.45rem;
	}
	.home-support-card {
		min-height: 3.25rem;
		padding: 0.5rem 0.7rem;
	}
	.home-support-card > svg {
		width: 1.7rem;
		height: 1.7rem;
	}
	.home-support-card strong {
		font-size: 0.76rem;
	}
	.home-support-card b {
		padding: 0.35rem 0.45rem;
	}
	.character-hud {
		height: clamp(11rem, 25vh, 15rem);
		padding: 0.7rem 0.8rem;
	}
	.character-stage {
		inset: 1.5rem 0 2.1rem;
	}
	.hud-status {
		right: 0.7rem;
		bottom: 0.5rem;
		left: 0.7rem;
		min-height: 2rem;
		padding: 0.35rem 0.5rem;
	}
	.instance-dock {
		padding: 0.6rem 0.7rem 0.55rem;
	}
	.dock-heading {
		margin-bottom: 0.4rem;
	}
	.instance-card,
	.instance-create-card {
		height: 5.5rem;
	}
	.instance-carousel {
		grid-auto-columns: min(16rem, 32vw);
		gap: 0.55rem;
	}
	.home-background-picker {
		top: 0.65rem;
		left: 1.5rem;
		right: 1.5rem;
	}
}

@media (max-width: 1100px) {
	.character-hud {
		display: none;
	}
	.hero-content {
		grid-template-columns: minmax(0, 1fr) minmax(14rem, 18rem);
	}
}

@media (max-width: 960px) {
	.hero-content {
		grid-template-columns: minmax(0, 1fr);
	}
	.character-column {
		display: none;
	}
}

@media (max-height: 760px) {
	.hero-content {
		padding-bottom: 0;
	}

	.title-row h1 {
		font-size: 2.7rem;
	}

	.hero-description {
		display: none;
	}

	.instance-meta {
		margin-top: 0.65rem;
	}

	.play-button {
		height: 3.35rem;
		margin-top: 0.75rem;
	}

	.instance-card {
		height: 6.5rem;
	}
}

@media (prefers-reduced-motion: reduce) {
	*,
	*::before,
	*::after {
		animation-duration: 1ms !important;
		transition-duration: 1ms !important;
	}
}
</style>
