<script setup>
import {
	ClipboardCopyIcon,
	DownloadIcon,
	EditIcon,
	EyeIcon,
	FolderIcon,
	FolderOpenIcon,
	LibraryIcon,
	PlayIcon,
	PlusIcon,
	SearchIcon,
	StarIcon,
	StopCircleIcon,
	TrashIcon,
	XIcon,
} from '@modrinth/assets'
import { Button, DropdownSelect, injectNotificationManager } from '@modrinth/ui'
import { formatCategoryHeader } from '@modrinth/utils'
import { useStorage } from '@vueuse/core'
import dayjs from 'dayjs'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'

import ContextMenu from '@/components/ui/ContextMenu.vue'
import Instance from '@/components/ui/Instance.vue'
import ConfirmModalWrapper from '@/components/ui/modal/ConfirmModalWrapper.vue'
import { launcherMessage, launcherText } from '@/helpers/launcher-language'
import { duplicate, edit, remove } from '@/helpers/profile.js'
import { get_profile_worlds } from '@/helpers/worlds'
import { libraryMatches, latestPlayedWorld, normalizedTags } from '@/helpers/library'
import {
	assignLibraryFolder,
	folderCatalog,
	folderNameError,
	matchesLibraryView,
	removeLibraryFolder,
	renameLibraryFolder,
} from '@/helpers/library-folders'

const { handleError } = injectNotificationManager()

const props = defineProps({
	instances: {
		type: Array,
		default() {
			return []
		},
	},
	label: {
		type: String,
		default: '',
	},
})
const instanceOptions = ref(null)
const instanceComponents = ref(null)

const currentDeleteInstance = ref(null)
const confirmModal = ref(null)

async function deleteProfile() {
	if (currentDeleteInstance.value) {
		instanceComponents.value = instanceComponents.value.filter(
			(x) => x.instance.path !== currentDeleteInstance.value,
		)
		try {
			await remove(currentDeleteInstance.value)
			const next = { ...organization.value }
			delete next[currentDeleteInstance.value]
			organization.value = next
			worldCache.delete(currentDeleteInstance.value)
		} catch (error) {
			handleError(error)
		}
	}
}

async function duplicateProfile(p) {
	await duplicate(p).catch(handleError)
}

const handleRightClick = (event, profilePathId) => {
	const item = instanceComponents.value?.find((x) => x.instance.path === profilePathId)
	if (!item) return
	const baseOptions = [
		{ name: 'move_folder' },
		{ name: organization.value[profilePathId]?.favorite ? 'unfavorite' : 'favorite' },
		{ type: 'divider' },
		{ name: 'add_content' },
		{ type: 'divider' },
		{ name: 'settings' },
		{ name: 'mods' },
		{ name: 'resource_packs' },
		{ name: 'shader_packs' },
		{ name: 'saves' },
		{ name: 'export' },
		{ name: 'repair' },
		{ type: 'divider' },
		{ name: 'duplicate' },
		{ name: 'open' },
		{ name: 'copy' },
		{ type: 'divider' },
		{
			name: 'delete',
			color: 'danger',
		},
	]

	instanceOptions.value.showMenu(
		event,
		item,
		item.playing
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
		case 'move_folder':
			showMoveDialog(args.item.instance)
			break
		case 'favorite':
		case 'unfavorite':
			toggleFavorite(args.item.instance.path)
			break
		case 'play':
			args.item.play(null, 'InstanceGridContextMenu')
			break
		case 'stop':
			args.item.stop(null, 'InstanceGridContextMenu')
			break
		case 'add_content':
			await args.item.addContent()
			break
		case 'settings':
			await args.item.openSettings()
			break
		case 'mods':
			await args.item.openContent('mod')
			break
		case 'resource_packs':
			await args.item.openFolder('resource_packs')
			break
		case 'shader_packs':
			await args.item.openFolder('shader_packs')
			break
		case 'saves':
			await args.item.openFolder('saves')
			break
		case 'export':
			await args.item.exportProfile()
			break
		case 'repair':
			await args.item.repair(null)
			break
		case 'duplicate':
			if (args.item.instance.install_stage == 'installed')
				await duplicateProfile(args.item.instance.path)
			break
		case 'open':
			await args.item.openFolder()
			break
		case 'copy':
			await navigator.clipboard.writeText(args.item.instance.path)
			break
		case 'delete':
			currentDeleteInstance.value = args.item.instance.path
			confirmModal.value.show()
			break
	}
}

const state = useStorage(
	`${props.label}-grid-display-state`,
	{
		group: 'None',
		sortBy: 'Last played',
	},
	localStorage,
	{ mergeDefaults: true },
)

if (!state.value.folderLayoutMigrated) {
	state.value = {
		...state.value,
		group: state.value.group === 'Папка' ? 'None' : state.value.group,
		folderLayoutMigrated: true,
	}
}
const search = ref('')
const organization = useStorage('blockera-library-organization', {})
const catalog = useStorage('blockera-library-folders', [])
const view = ref({ type: 'all', name: '' })
const tagFilter = ref('')
const foldersExpanded = ref(false)
const folders = computed(() => folderCatalog(catalog.value, organization.value))
const tags = computed(() => [...new Set(props.instances.flatMap((i) => i.groups ?? []))].sort())
// Snapshot legacy folder memberships into a durable catalog, so an empty folder survives.
watch(
	folders,
	(names) => {
		if (JSON.stringify(names) !== JSON.stringify(catalog.value)) catalog.value = names
		if (view.value.type === 'folder' && !names.includes(view.value.name)) {
			view.value = { type: 'all', name: '' }
		}
	},
	{ immediate: true },
)
const sidebarViews = computed(() =>
	[
		{
			type: 'all',
			name: '',
			label: launcherMessage('blockera.localized.d3a274f90fa3'),
			icon: LibraryIcon,
		},
		{
			type: 'favorites',
			name: '',
			label: launcherMessage('blockera.library.favorites'),
			icon: StarIcon,
		},
		...folders.value.map((name) => ({ type: 'folder', name, label: name, icon: FolderIcon })),
		{
			type: 'unassigned',
			name: '',
			label: launcherMessage('blockera.library.unassigned'),
			icon: FolderIcon,
		},
	].map((item) => ({
		...item,
		count: props.instances.filter((instance) =>
			matchesLibraryView(organization.value[instance.path] ?? {}, item),
		).length,
	})),
)
function activeView(item) {
	return view.value.type === item.type && view.value.name === item.name
}
function selectView(item) {
	view.value = { type: item.type, name: item.name }
	foldersExpanded.value = false
}
function canDrop(item) {
	return !!draggingPath.value && (item.type === 'folder' || item.type === 'unassigned')
}
const draggingPath = ref('')
const dropView = ref(null)
const dragPosition = ref({ x: 0, y: 0 })
const libraryRoot = ref(null)
let pendingDrag = null
let suppressDragClick = false

// Keep internal card dragging independent of the OS drag & drop pipeline.
// Tauri's native file-drop handler must stay enabled for importing mods and packs.
function startPointerDrag(path, event) {
	if (
		!event.isPrimary ||
		event.button !== 0 ||
		event.pointerType === 'touch' ||
		event.target.closest('button, input, select, a, textarea, [role="button"]')
	)
		return
	pendingDrag = {
		path,
		pointerId: event.pointerId,
		x: event.clientX,
		y: event.clientY,
		source: event.currentTarget,
		expanded: foldersExpanded.value,
	}
}
function folderAtPoint(event) {
	const row = document
		.elementFromPoint(event.clientX, event.clientY)
		?.closest('[data-library-drop]')
	if (!row || !libraryRoot.value?.contains(row)) return null
	return (
		sidebarViews.value.find(
			(item) =>
				item.type === row.dataset.libraryDrop &&
				item.name === row.dataset.folderName &&
				canDrop(item),
		) ?? null
	)
}
function movePointerDrag(event) {
	if (!pendingDrag || event.pointerId !== pendingDrag.pointerId) return
	if (!(event.buttons & 1)) {
		endPointerDrag()
		return
	}
	if (!draggingPath.value) {
		if (Math.hypot(event.clientX - pendingDrag.x, event.clientY - pendingDrag.y) < 6) return
		draggingPath.value = pendingDrag.path
		suppressDragClick = true
		foldersExpanded.value = true
		// Pointer capture keeps subsequent events local to the webview, even above child buttons.
		try {
			pendingDrag.source.setPointerCapture(event.pointerId)
		} catch {
			// Window-level listeners also work when capture is unavailable.
		}
	}
	event.preventDefault()
	dragPosition.value = {
		x: Math.max(8, Math.min(event.clientX + 16, window.innerWidth - 220)),
		y: Math.max(8, Math.min(event.clientY + 16, window.innerHeight - 52)),
	}
	dropView.value = folderAtPoint(event)
}
function endPointerDrag() {
	const drag = pendingDrag
	pendingDrag = null
	if (draggingPath.value && drag) {
		foldersExpanded.value = drag.expanded
		if (drag.source.hasPointerCapture?.(drag.pointerId))
			drag.source.releasePointerCapture(drag.pointerId)
	}
	draggingPath.value = ''
	dropView.value = null
}
function finishPointerDrag(event) {
	if (!pendingDrag || event.pointerId !== pendingDrag.pointerId) return
	if (draggingPath.value) {
		event.preventDefault()
		const item = folderAtPoint(event)
		const path = draggingPath.value
		if (item && props.instances.some((instance) => instance.path === path)) {
			organization.value = assignLibraryFolder(organization.value, path, item.name)
		}
	}
	endPointerDrag()
}
function cancelPointerDrag(event) {
	if (pendingDrag && event.pointerId === pendingDrag.pointerId) endPointerDrag()
}
function escapePointerDrag(event) {
	if (event.key === 'Escape' && pendingDrag) endPointerDrag()
}
function resetDragClick() {
	// A new intentional press must never inherit click suppression from a previous drag.
	suppressDragClick = false
}
function preventDragClick(event) {
	if (!suppressDragClick || event.detail === 0) return
	suppressDragClick = false
	event.preventDefault()
	event.stopImmediatePropagation()
}
onMounted(() => {
	window.addEventListener('pointerdown', resetDragClick, true)
	window.addEventListener('pointermove', movePointerDrag, { passive: false })
	window.addEventListener('pointerup', finishPointerDrag)
	window.addEventListener('pointercancel', cancelPointerDrag)
	window.addEventListener('keydown', escapePointerDrag)
	window.addEventListener('blur', endPointerDrag)
	window.addEventListener('click', preventDragClick, true)
})
onUnmounted(() => {
	endPointerDrag()
	window.removeEventListener('pointerdown', resetDragClick, true)
	window.removeEventListener('pointermove', movePointerDrag)
	window.removeEventListener('pointerup', finishPointerDrag)
	window.removeEventListener('pointercancel', cancelPointerDrag)
	window.removeEventListener('keydown', escapePointerDrag)
	window.removeEventListener('blur', endPointerDrag)
	window.removeEventListener('click', preventDragClick, true)
})
const folderDialog = ref(null)
const folderDialogMode = ref('create')
const folderTarget = ref('')
const folderDraft = ref('')
const folderError = ref('')
const moveTarget = ref(null)
const moveFolder = ref('')
const creatingForMove = ref(false)
function openFolderDialog(mode, item = null) {
	folderDialogMode.value = mode
	folderTarget.value = item?.name ?? ''
	folderDraft.value = mode === 'rename' ? folderTarget.value : ''
	folderError.value = ''
	creatingForMove.value = false
	folderDialog.value.showModal()
}
function createFromMove() {
	folderDraft.value = ''
	folderError.value = ''
	creatingForMove.value = true
	folderDialogMode.value = 'create'
}
function showMoveDialog(instance) {
	moveTarget.value = instance
	moveFolder.value = organization.value[instance.path]?.folder ?? ''
	folderDialogMode.value = 'move'
	folderError.value = ''
	creatingForMove.value = false
	folderDialog.value.showModal()
}
function returnFromCreate() {
	if (creatingForMove.value) {
		folderDialogMode.value = 'move'
		creatingForMove.value = false
	} else {
		folderDialog.value.close()
	}
}
function saveFolderDialog() {
	const mode = folderDialogMode.value
	if (mode === 'move') {
		if (
			!moveTarget.value ||
			!props.instances.some((instance) => instance.path === moveTarget.value.path)
		)
			return
		if (moveFolder.value && !folders.value.includes(moveFolder.value)) return
		organization.value = assignLibraryFolder(
			organization.value,
			moveTarget.value.path,
			moveFolder.value,
		)
		folderDialog.value.close()
		return
	}
	if (mode === 'remove') {
		const next = removeLibraryFolder(organization.value, folders.value, folderTarget.value)
		organization.value = next.organization
		catalog.value = next.folders
		if (view.value.type === 'folder' && view.value.name === folderTarget.value)
			selectView({ type: 'all', name: '' })
		folderDialog.value.close()
		return
	}
	const name = folderDraft.value.trim().slice(0, 64)
	const error = folderNameError(name, folders.value, mode === 'rename' ? folderTarget.value : null)
	if (error) {
		folderError.value = error
		return
	}
	if (mode === 'rename') {
		const next = renameLibraryFolder(organization.value, folders.value, folderTarget.value, name)
		if (!next) return
		organization.value = next.organization
		catalog.value = next.folders
		if (view.value.type === 'folder' && view.value.name === folderTarget.value)
			selectView({ type: 'folder', name })
	} else {
		catalog.value = [...folders.value, name]
		if (creatingForMove.value) {
			moveFolder.value = name
			returnFromCreate()
			return
		}
		selectView({ type: 'folder', name })
	}
	folderDialog.value.close()
}
watch(tags, (values) => {
	if (tagFilter.value && !values.includes(tagFilter.value)) tagFilter.value = ''
})
const worldSummaries = ref({})
const worldCache = new Map()
watch(
	() =>
		props.instances.map((i) => [
			i.path,
			`${i.last_played ?? ''}:${i.recent_time_played ?? 0}:${i.submitted_time_played ?? 0}`,
		]),
	async (profiles, _, onCleanup) => {
		let cancelled = false
		onCleanup(() => {
			cancelled = true
		})
		const pending = profiles.filter(
			([path, played]) => worldCache.get(path)?.played !== played || !worldCache.has(path),
		)
		async function worker() {
			while (!cancelled && pending.length) {
				const [path, played] = pending.shift()
				try {
					const worlds = await get_profile_worlds(path)
					if (cancelled) return
					const world = latestPlayedWorld(
						worlds.filter((world) => world.display_status !== 'hidden'),
					)
					worldCache.set(path, { played })
					worldSummaries.value[path] = world?.name ?? null
				} catch {
					if (!cancelled) worldSummaries.value[path] = false
				}
			}
		}
		await Promise.all(Array.from({ length: Math.min(3, pending.length) }, worker))
	},
	{ immediate: true },
)
function resetFilters() {
	search.value = ''
	tagFilter.value = ''
}

function toggleFavorite(path) {
	organization.value = {
		...organization.value,
		[path]: { ...organization.value[path], favorite: !organization.value[path]?.favorite },
	}
}
const organizeDialog = ref(null)
const organizeTarget = ref(null)
const draftFolder = ref('')
const draftTags = ref('')
const savingOrganization = ref(false)
function organize(instance) {
	organizeTarget.value = instance
	draftFolder.value = organization.value[instance.path]?.folder ?? ''
	draftTags.value = (instance.groups ?? []).join(', ')
	organizeDialog.value.showModal()
}
async function saveOrganization() {
	if (savingOrganization.value || !organizeTarget.value) return
	savingOrganization.value = true
	try {
		const path = organizeTarget.value.path
		await edit(path, { groups: normalizedTags(draftTags.value) })
		const name = draftFolder.value.trim().slice(0, 64)
		const existing = folders.value.find(
			(folder) => folder.toLocaleLowerCase() === name.toLocaleLowerCase(),
		)
		if (name && !existing) catalog.value = [...folders.value, name]
		organization.value = assignLibraryFolder(organization.value, path, existing ?? name)
		organizeDialog.value.close()
	} catch (error) {
		handleError(error)
	} finally {
		savingOrganization.value = false
	}
}

const filteredResults = computed(() => {
	const { group = 'None', sortBy = 'Last played' } = state.value

	const instances = props.instances.filter((instance) => {
		const meta = organization.value[instance.path] ?? {}
		return (
			matchesLibraryView(meta, view.value) &&
			(!tagFilter.value || instance.groups?.includes(tagFilter.value)) &&
			libraryMatches(instance, meta.folder ?? '', search.value)
		)
	})

	if (sortBy === 'Name') {
		instances.sort((a, b) => {
			return a.name.localeCompare(b.name)
		})
	}

	if (sortBy === 'Game version') {
		instances.sort((a, b) => {
			return a.game_version.localeCompare(b.game_version, undefined, { numeric: true })
		})
	}

	if (sortBy === 'Last played') {
		instances.sort((a, b) => {
			return dayjs(b.last_played ?? 0).diff(dayjs(a.last_played ?? 0))
		})
	}

	if (sortBy === 'Date created') {
		instances.sort((a, b) => {
			return dayjs(b.created ?? b.date_created).diff(dayjs(a.created ?? a.date_created))
		})
	}

	if (sortBy === 'Date modified') {
		instances.sort((a, b) => {
			return dayjs(b.modified ?? b.date_modified).diff(dayjs(a.modified ?? a.date_modified))
		})
	}

	const instanceMap = new Map()

	if (group === 'Loader') {
		instances.forEach((instance) => {
			const loader = formatCategoryHeader(instance.loader)
			if (!instanceMap.has(loader)) {
				instanceMap.set(loader, [])
			}

			instanceMap.get(loader).push(instance)
		})
	} else if (group === 'Game version') {
		instances.forEach((instance) => {
			if (!instanceMap.has(instance.game_version)) {
				instanceMap.set(instance.game_version, [])
			}

			instanceMap.get(instance.game_version).push(instance)
		})
	} else if (group === 'Папка') {
		instances.forEach((instance) => {
			const folder = organization.value[instance.path]?.folder
			const folderKey = folder ? 'folder:' + folder : 'folder-unassigned'
			if (!instanceMap.has(folderKey)) instanceMap.set(folderKey, [])
			instanceMap.get(folderKey).push(instance)
		})
	} else if (group === 'Group') {
		instances.forEach((instance) => {
			const groups = instance.groups?.length ? instance.groups : ['None']

			for (const category of groups) {
				if (!instanceMap.has(category)) {
					instanceMap.set(category, [])
				}

				instanceMap.get(category).push(instance)
			}
		})
	} else {
		return instanceMap.set('None', instances)
	}

	// For 'name', we intuitively expect the sorting to apply to the name of the group first, not just the name of the instance
	// ie: Category A should come before B, even if the first instance in B comes before the first instance in A
	if (sortBy === 'Name') {
		const sortedEntries = [...instanceMap.entries()].sort((a, b) => {
			// None should always be first
			if (a[0] === 'None' && b[0] !== 'None') {
				return -1
			}
			if (a[0] !== 'None' && b[0] === 'None') {
				return 1
			}
			return a[0].localeCompare(b[0])
		})
		instanceMap.clear()
		sortedEntries.forEach((entry) => {
			instanceMap.set(entry[0], entry[1])
		})
	}
	// default sorting would do 1.20.4 < 1.8.9 because 2 < 8
	// localeCompare with numeric=true puts 1.8.9 < 1.20.4 because 8 < 20
	if (group === 'Game version') {
		const sortedEntries = [...instanceMap.entries()].sort((a, b) => {
			return a[0].localeCompare(b[0], undefined, { numeric: true })
		})
		instanceMap.clear()
		sortedEntries.forEach((entry) => {
			instanceMap.set(entry[0], entry[1])
		})
	}

	return instanceMap
})
</script>
<template>
	<div ref="libraryRoot" class="library-organization">
		<aside
			class="library-folders"
			:class="{ expanded: foldersExpanded }"
			:aria-label="$t('blockera.library.folders')"
		>
			<button
				class="folders-toggle"
				type="button"
				:aria-expanded="foldersExpanded"
				@click="foldersExpanded = !foldersExpanded"
			>
				<FolderIcon /> {{ $t('blockera.library.folders') }} ·
				{{ sidebarViews.find(activeView)?.label }}
			</button>
			<h2>{{ $t('blockera.library.folders') }}</h2>
			<nav class="folder-list" :aria-label="$t('blockera.library.folders')">
				<div
					v-for="item in sidebarViews"
					:key="item.type + ':' + item.name"
					class="folder-row"
					:class="{
						active: activeView(item),
						'drop-target': canDrop(item),
						'drop-hover': dropView?.type === item.type && dropView?.name === item.name,
					}"
					:data-library-drop="item.type"
					:data-folder-name="item.name"
				>
					<button
						type="button"
						class="folder-select"
						:aria-pressed="activeView(item)"
						@click="selectView(item)"
					>
						<component :is="item.icon" aria-hidden="true" />
						<span :title="item.label">{{ item.label }}</span>
						<small>{{ item.count }}</small>
					</button>
					<div v-if="item.type === 'folder'" class="folder-actions">
						<button
							type="button"
							:aria-label="$t('blockera.library.rename-folder')"
							:title="$t('blockera.library.rename-folder')"
							@click="openFolderDialog('rename', item)"
						>
							<EditIcon />
						</button>
						<button
							type="button"
							:aria-label="$t('blockera.library.remove-folder')"
							:title="$t('blockera.library.remove-folder')"
							@click="openFolderDialog('remove', item)"
						>
							<TrashIcon />
						</button>
					</div>
				</div>
				<button type="button" class="folder-add" @click="openFolderDialog('create')">
					<PlusIcon /> {{ $t('blockera.library.new-folder') }}
				</button>
			</nav>
		</aside>
		<section class="library-content">
			<div class="library-toolbar">
				<div class="iconified-input flex-1">
					<SearchIcon />
					<input
						v-model="search"
						type="text"
						:placeholder="$t('blockera.localized.ru.ddf4ba7f27ee')"
						:aria-label="$t('blockera.localized.ru.f16bfc1e05f5')"
					/>
					<Button class="r-btn" @click="() => (search = '')">
						<XIcon />
					</Button>
				</div>
				<DropdownSelect
					v-slot="{ selected }"
					v-model="state.sortBy"
					name="Sort Dropdown"
					class="max-w-[16rem]"
					:display-name="launcherText"
					:options="['Name', 'Last played', 'Date created', 'Date modified', 'Game version']"
					:placeholder="$t('blockera.ui.b92e64f8b332')"
				>
					<span class="font-semibold text-primary">{{ $t('blockera.ui.9bb640e5a014') }} </span>
					<span class="font-semibold text-secondary">{{ launcherText(selected) }}</span>
				</DropdownSelect>
				<DropdownSelect
					v-slot="{ selected }"
					v-model="state.group"
					class="max-w-[16rem]"
					name="Group Dropdown"
					:display-name="launcherText"
					:options="['Папка', 'Group', 'Loader', 'Game version', 'None']"
					:placeholder="$t('blockera.ui.b92e64f8b332')"
				>
					<span class="font-semibold text-primary">{{ $t('blockera.ui.e357306c9e50') }} </span>
					<span class="font-semibold text-secondary">{{ launcherText(selected) }}</span>
				</DropdownSelect>
			</div>
			<div class="library-filters">
				<select v-model="tagFilter" :aria-label="$t('blockera.localized.ru.5213ee2316e4')">
					<option value="">{{ $t('blockera.localized.ru.4c3689f4bd55') }}</option>
					<option v-for="tag in tags" :key="tag" :value="tag">{{ tag }}</option>
				</select>
				<button v-if="search || tagFilter" type="button" @click="resetFilters">
					{{ $t('blockera.localized.ru.03ead01c5b2d') }}
				</button>
			</div>
			<Teleport to="body">
				<p
					v-if="draggingPath"
					class="drop-hint"
					:class="{ 'drop-hint-ready': dropView }"
					:style="{ left: dragPosition.x + 'px', top: dragPosition.y + 'px' }"
					role="status"
				>
					<FolderIcon />
					{{
						dropView
							? $t('blockera.library.drop-in-folder', { name: dropView.label })
							: $t('blockera.library.move-to-folder')
					}}
				</p>
			</Teleport>
			<p
				v-if="![...filteredResults.values()].some((items) => items.length)"
				class="library-empty"
				role="status"
			>
				{{
					view.type === 'folder' && !search && !tagFilter
						? $t('blockera.library.empty-folder')
						: $t('blockera.localized.ru.1c94fb0290aa')
				}}
			</p>
			<dialog
				ref="folderDialog"
				class="organize-dialog folder-dialog"
				aria-labelledby="folder-dialog-title"
			>
				<form @submit.prevent="saveFolderDialog">
					<h2 id="folder-dialog-title">
						{{
							folderDialogMode === 'move'
								? $t('blockera.library.move-build', { name: moveTarget?.name })
								: folderDialogMode === 'remove'
									? $t('blockera.library.remove-folder')
									: folderDialogMode === 'rename'
										? $t('blockera.library.rename-folder')
										: $t('blockera.library.new-folder')
						}}
					</h2>
					<template v-if="folderDialogMode === 'move'">
						<label
							>{{ $t('blockera.localized.ru.bc5431b599ff') }}
							<select v-model="moveFolder">
								<option value="">{{ $t('blockera.library.unassigned') }}</option>
								<option v-for="folder in folders" :key="folder" :value="folder">
									{{ folder }}
								</option>
							</select>
						</label>
						<button type="button" class="folder-add" @click="createFromMove">
							<PlusIcon /> {{ $t('blockera.library.new-folder') }}
						</button>
					</template>
					<p v-else-if="folderDialogMode === 'remove'">
						{{ $t('blockera.library.remove-folder-confirm', { name: folderTarget }) }}
					</p>
					<label v-else
						>{{ $t('blockera.library.folder-name') }}
						<input v-model="folderDraft" maxlength="64" required @input="folderError = ''" />
					</label>
					<p v-if="folderError" role="alert" class="folder-error">
						{{
							folderError === 'duplicate'
								? $t('blockera.library.duplicate-folder')
								: $t('blockera.library.folder-name-required')
						}}
					</p>
					<div class="folder-dialog-actions">
						<button type="button" @click="returnFromCreate">
							{{ $t('blockera.ui.77dfd2135f4d') }}
						</button>
						<button
							type="submit"
							class="folder-confirm"
							:class="{ danger: folderDialogMode === 'remove' }"
						>
							{{
								folderDialogMode === 'move'
									? $t('blockera.library.move')
									: folderDialogMode === 'remove'
										? $t('blockera.ui.f6fdbe48dc54')
										: folderDialogMode === 'rename'
											? $t('blockera.ui.efc007a393f6')
											: $t('blockera.localized.6e157c5da441')
							}}
						</button>
					</div>
				</form>
			</dialog>
			<dialog
				ref="organizeDialog"
				class="organize-dialog"
				aria-labelledby="organize-title"
				@cancel="savingOrganization && $event.preventDefault()"
			>
				<form @submit.prevent="saveOrganization">
					<h2 id="organize-title">
						{{ organizeTarget?.name }} · {{ $t('blockera.library.organization') }}
					</h2>
					<label
						>{{ $t('blockera.localized.ru.bc5431b599ff')
						}}<input
							v-model="draftFolder"
							list="library-folder-names"
							maxlength="64"
							:placeholder="$t('blockera.localized.ru.a4108805102c')"
					/></label>
					<datalist id="library-folder-names">
						<option v-for="folder in folders" :key="folder" :value="folder" />
					</datalist>
					<label
						>{{ $t('blockera.localized.ru.d8203fae6b31')
						}}<input
							v-model="draftTags"
							maxlength="700"
							:placeholder="$t('blockera.localized.ru.3e3844ac77b4')"
					/></label>
					<p>{{ $t('blockera.localized.ru.edc9d383b6cb') }}</p>
					<div class="library-filters">
						<button type="button" :disabled="savingOrganization" @click="organizeDialog.close()">
							{{ $t('blockera.ui.77dfd2135f4d') }}</button
						><button type="submit" :disabled="savingOrganization">
							{{
								savingOrganization
									? $t('blockera.skin-studio.saving')
									: $t('blockera.ui.efc007a393f6')
							}}
						</button>
					</div>
				</form>
			</dialog>
			<div
				v-for="instanceSection in Array.from(filteredResults, ([key, value]) => ({
					key,
					value,
				}))"
				:key="instanceSection.key"
				class="row"
			>
				<div v-if="instanceSection.key !== 'None'" class="divider">
					<p>
						{{
							instanceSection.key.startsWith('folder:') && state.group === 'Папка'
								? instanceSection.key.slice(7)
								: instanceSection.key === 'folder-unassigned' && state.group === 'Папка'
									? $t('blockera.library.unassigned')
									: instanceSection.key
						}}
					</p>
					<hr aria-hidden="true" />
				</div>
				<section class="instances">
					<div
						v-for="instance in instanceSection.value"
						:key="instance.path + instance.install_stage"
						class="library-drag-source"
						:class="{ 'dragging-card': draggingPath === instance.path }"
						@pointerdown="startPointerDrag(instance.path, $event)"
						@lostpointercapture="cancelPointerDrag"
						@dragstart.prevent
					>
						<Instance
							ref="instanceComponents"
							:instance="instance"
							:library-meta="{
								...organization[instance.path],
								tags: instance.groups ?? [],
								world:
									worldSummaries[instance.path] === null
										? $t('blockera.library.world-not-played')
										: worldSummaries[instance.path] === false
											? $t('blockera.library.world-read-error')
											: (worldSummaries[instance.path] ?? $t('blockera.localized.ru.c15b97007396')),
							}"
							@menu="(event) => handleRightClick(event, instance.path)"
							@favorite="toggleFavorite(instance.path)"
							@organize="organize(instance)"
							@contextmenu.prevent.stop="(event) => handleRightClick(event, instance.path)"
						/>
					</div>
				</section>
			</div>
		</section>
	</div>
	<ConfirmModalWrapper
		ref="confirmModal"
		:title="$t('blockera.ui.ce48c5ce17ea')"
		:description="$t('blockera.ui.5d501fa5d0c8')"
		:has-to-type="false"
		:proceed-label="$t('blockera.ui.f6fdbe48dc54')"
		@proceed="deleteProfile"
	/>
	<ContextMenu ref="instanceOptions" @option-clicked="handleOptionsClick">
		<template #move_folder><FolderIcon /> {{ $t('blockera.library.move-to-folder') }}</template>
		<template #favorite><StarIcon /> {{ $t('blockera.localized.ru.e6794c0df674') }}</template>
		<template #unfavorite><StarIcon /> {{ $t('blockera.localized.ru.d9f48a75fd7a') }}</template>
		<template #play> <PlayIcon /> {{ $t('blockera.ui.5d12bd53552c') }} </template>
		<template #stop> <StopCircleIcon /> {{ $t('blockera.ui.9e253470c876') }} </template>
		<template #add_content> <PlusIcon /> {{ $t('blockera.ui.3ba372ed53e9') }} </template>
		<template #settings> <EyeIcon /> {{ $t('blockera.localized.29178a29ccf9') }} </template>
		<template #mods> <PlusIcon /> {{ $t('blockera.localized.331f1a6c3d2e') }} </template>
		<template #resource_packs> <FolderOpenIcon /> {{ $t('blockera.ui.5aa8824d5c30') }} </template>
		<template #shader_packs> <FolderOpenIcon /> {{ $t('blockera.ui.92973587e76f') }} </template>
		<template #saves> <FolderOpenIcon /> {{ $t('blockera.ui.8e4d9728828a') }} </template>
		<template #export>
			<ClipboardCopyIcon /> {{ $t('blockera.localized.ru.dd5016c82982') }}
		</template>
		<template #repair> <DownloadIcon /> {{ $t('blockera.localized.ru.22df14bc9141') }} </template>
		<template #duplicate>
			<ClipboardCopyIcon /> {{ $t('blockera.localized.ru.c9a3458cb504') }}</template
		>
		<template #delete> <TrashIcon /> {{ $t('blockera.ui.e963907dac5c') }} </template>
		<template #open> <FolderOpenIcon /> {{ $t('blockera.ui.f963014162aa') }} </template>
		<template #copy>
			<ClipboardCopyIcon /> {{ $t('blockera.localized.ru.8a5b6a5addb1') }}
		</template>
	</ContextMenu>
</template>
<style lang="scss" scoped>
.library-organization {
	display: grid;
	grid-template-columns: minmax(12rem, 17rem) minmax(0, 1fr);
	gap: 1.4rem;
	align-items: start;
	min-width: 0;
}
.library-folders {
	min-width: 0;
	padding: 0.6rem 1rem 1rem 0;
	border-right: 1px solid rgba(226, 232, 240, 0.16);
}
.library-folders h2 {
	margin: 0 0 0.85rem;
	font-size: 0.75rem;
	font-weight: 700;
	letter-spacing: 0.1em;
	text-transform: uppercase;
	color: var(--color-secondary);
}
.folder-list {
	display: flex;
	flex-direction: column;
	gap: 0.3rem;
}
.folder-row {
	display: flex;
	align-items: center;
	gap: 0.2rem;
	min-width: 0;
	border: 1px solid transparent;
	border-radius: 0.65rem;
	transition:
		background-color 140ms ease,
		border-color 140ms ease;
}
.folder-row.active {
	background: rgba(167, 107, 238, 0.14);
	border-color: rgba(192, 132, 252, 0.55);
}
.folder-row:hover {
	background: rgba(226, 232, 240, 0.06);
}
.folder-row.drop-target {
	border-style: dashed;
	border-color: rgba(192, 132, 252, 0.55);
}
.folder-row.drop-hover {
	background: rgba(168, 85, 247, 0.25);
	border-color: #d8b4fe;
	box-shadow: 0 0 0 2px rgba(192, 132, 252, 0.25);
}
.folder-select,
.folder-add,
.folders-toggle {
	display: flex;
	align-items: center;
	gap: 0.65rem;
	padding: 0.65rem 0.75rem;
	min-width: 0;
	background: transparent;
	color: var(--color-contrast);
	border: 0;
	text-align: left;
	font-weight: 600;
	cursor: pointer;
}
.folder-select {
	flex: 1;
}
.folder-select svg,
.folder-add svg,
.folders-toggle svg {
	flex-shrink: 0;
	width: 1.1rem;
	height: 1.1rem;
}
.folder-select span {
	min-width: 0;
	flex: 1;
	overflow: hidden;
	text-overflow: ellipsis;
	white-space: nowrap;
}
.folder-select small {
	font-size: 0.75rem;
	color: var(--color-secondary);
}
.folder-actions {
	display: flex;
	gap: 0.1rem;
	padding-right: 0.2rem;
}
.folder-actions button {
	border: 0;
	background: transparent;
	color: var(--color-secondary);
	padding: 0.35rem;
	border-radius: 0.35rem;
}
.folder-actions button:hover {
	background: #a855f733;
	color: var(--color-contrast);
}
.folder-add {
	color: #d8b4fe;
	margin-top: 0.4rem;
}
.folder-add:hover {
	color: #f3e8ff;
}
.folder-select:focus-visible,
.folder-actions button:focus-visible,
.folder-add:focus-visible,
.folders-toggle:focus-visible {
	outline: 2px solid #c084fc;
	outline-offset: 2px;
}
.folders-toggle {
	display: none;
}
.library-content {
	min-width: 0;
	display: flex;
	flex-direction: column;
	gap: 0.8rem;
}
.library-toolbar {
	display: flex;
	flex-wrap: wrap;
	min-width: 0;
	gap: 0.5rem;
}
.library-toolbar .iconified-input {
	flex: 1 1 13rem;
	min-width: 0;
}
.library-toolbar input {
	min-width: 0;
	padding-right: 3rem;
}
.library-empty,
.drop-hint {
	padding: 1.1rem;
	margin: 0;
	border-radius: 0.75rem;
	color: var(--color-secondary);
	border: 1px solid rgba(226, 232, 240, 0.15);
}
.drop-hint {
	position: fixed;
	z-index: 9999;
	pointer-events: none;
	display: flex;
	align-items: center;
	gap: 0.6rem;
	max-width: min(13rem, 90vw);
	padding: 0.65rem 0.85rem;
	border: 1px solid #c084fc;
	color: #f3e8ff;
	background: #21152f;
	font-size: 0.85rem;
	box-shadow: 0 6px 24px #0008;
}
.drop-hint svg {
	flex-shrink: 0;
	width: 1rem;
	height: 1rem;
}
.drop-hint-ready {
	background: #43216b;
	border-color: #e9d5ff;
}
.library-drag-source {
	display: flex;
	min-width: 0;
	user-select: none;
	cursor: grab;
}
.library-drag-source :deep(.instance-library-cell) {
	flex: 1;
}
.library-drag-source :deep(.instance-library-card) {
	cursor: grab;
}
.dragging-card {
	opacity: 0.55;
	cursor: grabbing;
}
.dragging-card :deep(.instance-library-card) {
	cursor: grabbing;
}
.folder-dialog select,
.folder-dialog-actions button {
	padding: 0.55rem 0.75rem;
	border: 1px solid var(--color-divider);
	border-radius: 0.6rem;
	background: var(--color-bg);
	color: var(--color-contrast);
}
.folder-dialog-actions {
	display: flex;
	flex-wrap: wrap;
	justify-content: flex-end;
	gap: 0.55rem;
}
.folder-dialog-actions .folder-confirm {
	background: #c084fc;
	border-color: #c084fc;
	color: #160926;
	font-weight: 700;
}
.folder-dialog-actions .folder-confirm.danger {
	color: #fecaca;
	border-color: #f87171;
	background: #7f1d1d;
}
.folder-dialog .folder-error {
	color: #fca5a5;
}
@media (max-width: 850px) {
	.library-organization {
		grid-template-columns: minmax(0, 1fr);
		gap: 0.7rem;
	}
	.library-folders {
		padding: 0;
		border-right: 0;
	}
	.library-folders h2,
	.library-folders:not(.expanded) .folder-list {
		display: none;
	}
	.folders-toggle {
		display: flex;
		width: 100%;
		border: 1px solid rgba(226, 232, 240, 0.15);
		border-radius: 0.65rem;
		margin-bottom: 0.3rem;
	}
}
.library-filters {
	display: flex;
	flex-wrap: wrap;
	gap: 0.5rem;
}
.library-filters button,
.library-filters select,
.organize-dialog input {
	padding: 0.55rem 0.75rem;
	border: 1px solid var(--color-divider);
	border-radius: 0.6rem;
	background: var(--color-bg);
	color: var(--color-contrast);
}
.library-filters .active {
	border-color: #b371ec;
	background: #a563df30;
}
.organize-dialog {
	width: min(32rem, calc(100vw - 3rem));
	border: 1px solid #b371ec80;
	border-radius: 1rem;
	padding: 1.5rem;
	background: var(--color-bg-raised);
	color: var(--color-contrast);
}
.organize-dialog::backdrop {
	background: #030510b0;
}
.organize-dialog form,
.organize-dialog label {
	display: flex;
	flex-direction: column;
	gap: 0.75rem;
}
.organize-dialog h2 {
	font-size: 1.2rem;
	margin: 0;
}
.organize-dialog p {
	color: var(--color-secondary);
	font-size: 0.85rem;
}

.row {
	display: flex;
	flex-direction: column;
	align-items: flex-start;
	width: 100%;

	.divider {
		display: flex;
		justify-content: space-between;
		align-items: center;
		width: 100%;
		gap: 1rem;
		margin-bottom: 1rem;

		p {
			margin: 0;
			font-size: 1rem;
			white-space: nowrap;
			color: var(--color-contrast);
		}

		hr {
			background-color: var(--color-gray);
			height: 1px;
			width: 100%;
			border: none;
		}
	}
}

.header {
	display: flex;
	flex-direction: row;
	flex-wrap: wrap;
	justify-content: space-between;
	gap: 1rem;
	align-items: inherit;
	margin: 1rem 1rem 0 !important;
	padding: 1rem;
	width: calc(100% - 2rem);

	.iconified-input {
		flex-grow: 1;

		input {
			min-width: 100%;
		}
	}

	.sort-dropdown {
		width: 10rem;
	}

	.filter-dropdown {
		width: 15rem;
	}

	.group-dropdown {
		width: 10rem;
	}

	.labeled_button {
		display: flex;
		flex-direction: row;
		align-items: center;
		gap: 0.5rem;
		white-space: nowrap;
	}
}

.instances {
	display: grid;
	grid-template-columns: repeat(auto-fill, minmax(min(100%, 24rem), 1fr));
	width: 100%;
	gap: 0.75rem;
	grid-auto-rows: 1fr;
	align-items: stretch;
	margin-right: auto;
	scroll-behavior: smooth;
	overflow-y: auto;
}
</style>
