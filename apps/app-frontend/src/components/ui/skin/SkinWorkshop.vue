<script setup lang="ts">
import {
	CheckIcon,
	DownloadIcon,
	ImageIcon,
	PaintbrushIcon,
	RedoIcon,
	RotateClockwiseIcon,
	SaveIcon,
	SearchIcon,
	SparklesIcon,
	UndoIcon,
	UserIcon,
	UploadIcon,
} from '@modrinth/assets'
import {
	computed,
	nextTick,
	onMounted,
	onBeforeUnmount,
	ref,
	shallowRef,
	useTemplateRef,
	watch,
} from 'vue'
import { openUrl } from '@tauri-apps/plugin-opener'
import { useI18n } from 'vue-i18n'
import { onBeforeRouteLeave } from 'vue-router'

import steveSkin from '@/assets/skins/steve.png'
import SkinPaintPreview from '@/components/ui/skin/SkinPaintPreview.vue'
import WardrobePartIcon from '@/components/ui/skin/WardrobePartIcon.vue'
import MosaicaryCatalog from '@/components/ui/skin/MosaicaryCatalog.vue'
import {
	canRemixMosaicary,
	getMosaicaryPng,
	MosaicaryRateLimit,
	type MosaicarySkin,
} from '@/helpers/mosaicary-catalog'
import {
	outfitSelection,
	recordOutfit,
	removeOutfitCategory,
	type OutfitState,
} from '@/helpers/skin-outfit'
import SkinMediaStudio from '@/components/ui/skin/SkinMediaStudio.vue'
import {
	addSkinAccessory,
	composeSkinPart,
	donorPartPreview,
	dressLayerMask,
	DRESS_CATEGORIES,
	DRESS_PRESETS,
	type DressCategory,
	type DressLayer,
	type DressPreset,
	presetPixels,
} from '@/helpers/skin-dress'
import {
	fillSkinFace,
	partForRegion,
	type Pixel,
	resizeSkinArms,
	SKIN_PARTS,
	SKIN_SIZE,
	skinFaceMask,
	type SkinLayer,
	type SkinPart,
	visitLine,
} from '@/helpers/skin-paint'
import {
	catalogPreviewUrl,
	catalogTextureUrl,
	loadSkinCatalog,
	searchSkinCatalog,
	type SkinCatalogItem,
} from '@/helpers/skin-catalog'
import { autoTonePixel, brushOffsets, createSkinMirrorMap } from '@/helpers/skin-tone'
import {
	add_and_equip_custom_skin,
	add_custom_skin,
	determineModelType,
	export_skin_png,
	get_normalized_skin_texture,
	normalize_skin_texture,
	type Skin,
	skin_error_message,
	type SkinModel,
} from '@/helpers/skins'

const props = defineProps<{
	initialSkin?: Skin
	templates: Skin[]
	savedSkins?: Skin[]
	donorImage?: (skin: Skin) => string | undefined
	accountId?: string
	activeAccountId?: string
	playerName?: string
}>()
const emit = defineEmits<{ close: []; saved: [] }>()
const { t } = useI18n()
const namespace = 'blockera.skin-studio.'
const tr = (key: string) => t(namespace + key)
const texture = document.createElement('canvas')
texture.width = texture.height = SKIN_SIZE
const ctx = texture.getContext('2d', { willReadFrequently: true })!
const atlas = useTemplateRef('atlas')
const workshop = useTemplateRef('workshop')
const upload = useTemplateRef('upload')
const saveTrigger = useTemplateRef('saveTrigger')
const saveChoiceFirst = useTemplateRef('saveChoiceFirst')
const revision = ref(0)
const editorMode = ref<'dress' | 'paint'>('dress')
const dressCategory = ref<DressCategory>('base')
const outfit = shallowRef<OutfitState>({
	baseName: props.initialSkin?.name || tr(props.initialSkin ? 'original' : 'steve'),
	operations: [],
})
const outfitSlots = computed(() =>
	Object.fromEntries(
		DRESS_CATEGORIES.map((category) => [category, outfitSelection(outfit.value, category)]),
	),
)
const outfitCount = computed(
	() =>
		DRESS_CATEGORIES.filter((category) => category !== 'base' && outfitSlots.value[category])
			.length,
)
const dressFullView = ref(false)
const hasDetailView = computed(() =>
	['head', 'top', 'pants', 'shoes'].includes(dressCategory.value),
)
const dressFrame = computed<DressCategory>(() =>
	dressFullView.value ? 'base' : dressCategory.value,
)
const dressLayer = ref<DressLayer>('both')
// Never select the entire outer layer by default.
const accessoryParts = ref<SkinPart[]>(['head'])
const donorCanvas = document.createElement('canvas')
donorCanvas.width = donorCanvas.height = SKIN_SIZE
const donorContext = donorCanvas.getContext('2d', { willReadFrequently: true })!
const donorRevision = ref(0)
function toggleAccessoryPart(part: SkinPart) {
	accessoryParts.value = accessoryParts.value.includes(part)
		? accessoryParts.value.filter((selected) => selected !== part)
		: [...accessoryParts.value, part]
}

const dressCanvas = document.createElement('canvas')
dressCanvas.width = dressCanvas.height = SKIN_SIZE
const dressContext = dressCanvas.getContext('2d', { willReadFrequently: true })!
const dressRevision = ref(0)
const donorInput = useTemplateRef('donorInput')
const donor = shallowRef<{
	accessory?: boolean
	whole?: boolean
	remoteSkin?: MosaicarySkin
	remixAuthorized?: boolean
	id: string
	label: string
	preview?: string
	pixels: ImageData
	variant: 'CLASSIC' | 'SLIM'
	preset: boolean
}>()
const donorFrame = computed<DressCategory>(() => {
	if (donor.value?.whole) return 'base'
	if (dressCategory.value !== 'accessories') return dressCategory.value
	const parts = accessoryParts.value
	if (!parts.length) return 'base'
	if (parts.every((part) => part === 'head')) return 'head'
	if (parts.every((part) => part === 'torso' || part.endsWith('arm'))) return 'top'
	if (parts.every((part) => part.endsWith('leg'))) return 'pants'
	return 'base'
})
const donorOutline = computed<SkinPart | ''>(() =>
	dressCategory.value === 'accessories' && !donor.value?.whole && accessoryParts.value.length === 1
		? accessoryParts.value[0]
		: '',
)
const donorLoading = ref(false)
const donorError = ref('')
const dressApplied = ref(false)
const dressChanged = ref(false)
type DressSource = 'saved' | 'templates' | 'presets' | 'catalog' | 'mosaicary'
const dressSource = ref<DressSource>('mosaicary')
const mosaicaryEquipped = ref(false)
let mosaicaryController: AbortController | undefined
const catalogItems = shallowRef<SkinCatalogItem[]>([])
const catalogLoading = ref(false)
const catalogError = ref(false)
const catalogSearch = ref('')
const catalogGroup = ref('')
const catalogLimit = ref(30)
let catalogRequest = 0
const catalogKind = computed(() =>
	dressSource.value === 'catalog' || dressCategory.value === 'base' ? 'skins' : dressCategory.value,
)
const isCatalog = computed(() => dressSource.value === 'presets' || dressSource.value === 'catalog')
const catalogGroups = computed(() => [...new Set(catalogItems.value.map((item) => item.group))])
const filteredCatalog = computed(() =>
	searchSkinCatalog(catalogItems.value, catalogSearch.value, catalogGroup.value),
)
const visibleCatalog = computed(() => filteredCatalog.value.slice(0, catalogLimit.value))
async function refreshCatalog() {
	const request = ++catalogRequest
	if (editorMode.value !== 'dress' || !isCatalog.value) return
	catalogLoading.value = true
	catalogError.value = false
	catalogItems.value = []
	try {
		const kind = catalogKind.value
		const items = await loadSkinCatalog(kind)
		if (request === catalogRequest) catalogItems.value = items
	} catch {
		if (request === catalogRequest) catalogError.value = true
	} finally {
		if (request === catalogRequest) catalogLoading.value = false
	}
}
const donorModel = ref<'CLASSIC' | 'SLIM'>('CLASSIC')
let donorRequest = 0

const dressPresets = computed(() =>
	DRESS_PRESETS.filter((item) => item.category === dressCategory.value),
)
const availableDonors = computed(() =>
	dressSource.value === 'saved' ? (props.savedSkins ?? []) : props.templates,
)
const dressLayerMode = computed<DressLayer>(() =>
	dressCategory.value === 'base'
		? 'base'
		: dressCategory.value === 'accessories' || donor.value?.preset
			? 'outer'
			: dressLayer.value,
)
const dressHasPreview = computed(() => !!donor.value && (donor.value.whole || dressChanged.value))
const displayVariant = computed(() => variant.value)
const dressedRevision = computed(() => revision.value)
const activeTexture = computed(() => texture)
const visibleView = computed(() => (editorMode.value === 'dress' ? 'model' : view.value))

function modelType(model: SkinModel): 'CLASSIC' | 'SLIM' {
	return model === 'SLIM' ? 'SLIM' : 'CLASSIC'
}
function cancelDressPreview() {
	mosaicaryController?.abort()
	mosaicaryController = undefined
	donorRequest++
	donor.value = undefined
	donorLoading.value = false
	donorError.value = ''
	dressApplied.value = false
	refreshDressPreview()
}
function switchMode(mode: 'dress' | 'paint') {
	if (busy.value || mode === editorMode.value) return
	endStroke()
	if (mode === 'paint') cancelDressPreview()
	editorMode.value = mode
	if (mode === 'dress') refreshDressPreview()
}
function chooseCategory(category: DressCategory) {
	if (dressCategory.value === category) return
	cancelDressPreview()
	dressCategory.value = category
	dressFullView.value = false
	dressSource.value = category === 'base' ? 'mosaicary' : 'presets'
}
function chooseSource(source: DressSource) {
	cancelDressPreview()
	dressSource.value = source
}
async function loadDonor(
	id: string,
	label: string,
	getSource: () => Promise<{ pixels: ImageData; variant: 'CLASSIC' | 'SLIM' }>,
	preset = false,
	accessory = false,
	preview?: string,
	remoteSkin?: MosaicarySkin,
) {
	if (busy.value) return
	const request = ++donorRequest
	donorLoading.value = true
	donorError.value = ''
	donor.value = undefined
	dressApplied.value = false
	refreshDressPreview()
	try {
		const source = await getSource()
		if (request !== donorRequest) return
		donor.value = {
			...source,
			id,
			label,
			preset,
			accessory:
				accessory ||
				(!!remoteSkin && dressCategory.value === 'accessories' && canRemixMosaicary(remoteSkin)),
			preview,
			remoteSkin,
			whole: !!remoteSkin && (dressCategory.value === 'base' || !canRemixMosaicary(remoteSkin)),
		}
		donorModel.value = source.variant
		refreshDressPreview()
	} catch (err) {
		if (request === donorRequest)
			donorError.value = tr(
				err instanceof MosaicaryRateLimit ? 'mosaicary-rate-limit' : 'dress-load-error',
			)
	} finally {
		if (request === donorRequest) donorLoading.value = false
	}
}
function selectDonor(skin?: Skin) {
	const id = skin ? skin.texture_key + ':' + skin.variant : 'steve'
	void loadDonor(id, skin?.name || (skin ? tr('dress-source') : tr('steve')), async () => {
		const url = skin ? await get_normalized_skin_texture(skin) : steveSkin
		const sourceModel =
			skin?.variant === 'UNKNOWN'
				? await determineModelType(url)
				: modelType(skin?.variant ?? 'CLASSIC')
		return { pixels: await imageData(url), variant: sourceModel }
	})
}
async function importDonor(event: Event) {
	const input = event.target as HTMLInputElement
	const file = input.files?.[0]
	input.value = ''
	if (!file) return
	await loadDonor('import:' + file.name, file.name, async () => {
		if (!file.name.toLowerCase().endsWith('.png') || file.size > 2 * 1024 * 1024)
			throw new Error(tr('png-size'))
		const bytes = await normalize_skin_texture(new Uint8Array(await file.arrayBuffer()))
		const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: 'image/png' }))
		try {
			return { pixels: await imageData(url), variant: await determineModelType(url) }
		} finally {
			URL.revokeObjectURL(url)
		}
	})
}
function selectCatalogItem(item: SkinCatalogItem) {
	const clothing = item.category !== 'skins'
	void loadDonor(
		'catalog:' + item.id,
		item.name,
		async () => ({ pixels: await imageData(catalogTextureUrl(item)), variant: 'CLASSIC' }),
		clothing,
		item.category === 'accessories',
		catalogPreviewUrl(item),
	)
}

function selectMosaicarySkin(skin: MosaicarySkin) {
	if (busy.value) return
	mosaicaryController?.abort()
	const controller = new AbortController()
	mosaicaryController = controller
	mosaicaryEquipped.value = false
	const wholePreview = dressCategory.value === 'base' || !canRemixMosaicary(skin)
	const label = !wholePreview && skin.by ? skin.name + ' · ' + skin.by + ' · CC0' : skin.name
	void loadDonor(
		'mosaicary:' + skin.id,
		label,
		async () => {
			const bytes = await getMosaicaryPng(skin, 'preview', controller.signal)
			const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: 'image/png' }))
			try {
				return { pixels: await imageData(url), variant: skin.variant }
			} finally {
				URL.revokeObjectURL(url)
			}
		},
		false,
		false,
		skin.picture,
		skin,
	)
}
function remixMosaicaryPart() {
	const selected = donor.value
	if (!selected?.remoteSkin || !selected.whole || busy.value) return
	const skin = selected.remoteSkin
	const openlyLicensed = canRemixMosaicary(skin)
	if (
		!openlyLicensed &&
		!selected.remixAuthorized &&
		!window.confirm(tr('mosaicary-confirm-private-remix'))
	)
		return
	const credit = [skin.by, skin.license?.toUpperCase() || tr('mosaicary-no-license')]
		.filter(Boolean)
		.join(' · ')
	donor.value = {
		...selected,
		whole: false,
		remixAuthorized: !openlyLicensed || selected.remixAuthorized,
		accessory: dressCategory.value === 'accessories',
		label: skin.name + (credit ? ' · ' + credit : ''),
	}
	refreshDressPreview()
}
function restoreMosaicaryWhole() {
	if (!donor.value?.remoteSkin || busy.value) return
	donor.value = { ...donor.value, whole: true }
	refreshDressPreview()
}
function viewMosaicarySource() {
	const skin = donor.value?.remoteSkin
	if (skin) void openUrl(skin.page).catch(() => {})
}
async function equipMosaicaryWhole() {
	const skin = donor.value?.remoteSkin
	if (!skin || !donor.value?.whole || busy.value || !canApply.value) return
	if (!window.confirm(tr('mosaicary-confirm-equip') + '\n' + skin.name)) return
	saving.value = true
	donorError.value = ''
	mosaicaryEquipped.value = false
	try {
		const bytes = await getMosaicaryPng(skin, 'download')
		const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: 'image/png' }))
		try {
			await imageData(url)
		} finally {
			URL.revokeObjectURL(url)
		}
		if (!canApply.value) throw new Error(tr('account-changed'))
		await add_and_equip_custom_skin(bytes, skin.variant, undefined, props.accountId)
		mosaicaryEquipped.value = true
		emit('saved')
	} catch (err) {
		donorError.value =
			err instanceof MosaicaryRateLimit
				? tr('mosaicary-rate-limit')
				: skin_error_message(err, tr('save-error'))
	} finally {
		saving.value = false
	}
}
onBeforeUnmount(() => mosaicaryController?.abort())

function selectPreset(preset: DressPreset) {
	cancelDressPreview()
	const pixels = ctx.createImageData(SKIN_SIZE, SKIN_SIZE)
	const model = modelType(variant.value)
	pixels.data.set(presetPixels(preset, model))
	donor.value = {
		id: 'preset:' + preset.id,
		label: tr('dress-preset-' + preset.id),
		preview: presetImages[preset.id],
		pixels,
		variant: model,
		preset: true,
	}
	donorModel.value = model
	refreshDressPreview()
}
function presetPreview(preset: DressPreset) {
	const source = document.createElement('canvas')
	source.width = source.height = SKIN_SIZE
	const context = source.getContext('2d')!
	const data = context.createImageData(SKIN_SIZE, SKIN_SIZE)
	data.data.set(presetPixels(preset, 'CLASSIC'))
	context.putImageData(data, 0, 0)
	const preview = document.createElement('canvas')
	preview.width = 16
	preview.height = 32
	const out = preview.getContext('2d')!
	const faces =
		preset.category === 'base'
			? [
					[8, 8, 8, 8, 4, 0],
					[20, 20, 8, 12, 4, 8],
					[44, 20, 4, 12, 0, 8],
					[36, 52, 4, 12, 12, 8],
					[4, 20, 4, 12, 4, 20],
					[20, 52, 4, 12, 8, 20],
				]
			: [
					[40, 8, 8, 8, 4, 0],
					[20, 36, 8, 12, 4, 8],
					[44, 36, 4, 12, 0, 8],
					[52, 52, 4, 12, 12, 8],
					[4, 36, 4, 12, 4, 20],
					[4, 52, 4, 12, 8, 20],
				]
	for (const [x, y, w, h, dx, dy] of faces) {
		out.drawImage(source, x, y, w, h, dx, dy, w, h)
	}
	const result = document.createElement('canvas')
	const crop =
		preset.category === 'head'
			? [4, 0, 8, 8]
			: preset.category === 'top'
				? [0, 8, 16, 12]
				: preset.category === 'pants'
					? [4, 20, 8, 8]
					: preset.category === 'shoes'
						? [4, 28, 8, 4]
						: [0, 0, 16, 32]
	result.width = crop[2]
	result.height = crop[3]
	result
		.getContext('2d')!
		.drawImage(
			preview,
			...(crop as [number, number, number, number]),
			0,
			0,
			result.width,
			result.height,
		)
	return result.toDataURL()
}
const stevePreview = ref(steveSkin)
async function loadStevePreview() {
	try {
		const pixels = await imageData(steveSkin)
		const source = document.createElement('canvas')
		source.width = source.height = 64
		source.getContext('2d')!.putImageData(pixels, 0, 0)
		const front = document.createElement('canvas')
		front.width = 16
		front.height = 32
		const render = front.getContext('2d')!
		for (const [x, y, w, h, dx, dy] of [
			[8, 8, 8, 8, 4, 0],
			[20, 20, 8, 12, 4, 8],
			[44, 20, 4, 12, 0, 8],
			[36, 52, 4, 12, 12, 8],
			[4, 20, 4, 12, 4, 20],
			[20, 52, 4, 12, 8, 20],
			[40, 8, 8, 8, 4, 0],
			[20, 36, 8, 12, 4, 8],
			[44, 36, 4, 12, 0, 8],
			[52, 52, 4, 12, 12, 8],
			[4, 36, 4, 12, 4, 20],
			[4, 52, 4, 12, 8, 20],
		]) {
			render.drawImage(source, x, y, w, h, dx, dy, w, h)
		}
		stevePreview.value = front.toDataURL()
	} catch {
		/* The built-in texture remains usable as a fallback. */
	}
}
const presetImages = Object.fromEntries(
	DRESS_PRESETS.map((preset) => [preset.id, presetPreview(preset)]),
)
function effectiveDonorPixels() {
	const source = donor.value!
	if (dressCategory.value === 'accessories' || dressLayerMode.value === 'outer')
		return source.pixels.data
	// Enforce Minecraft's opaque base rule only on the part being copied. Keep
	// exact outer alpha and retain the same data for later outfit replay.
	const pixels = source.pixels.data.slice()
	dressLayerMask(donorModel.value, dressCategory.value, 'base').forEach((region, i) => {
		if (region) pixels[i * 4 + 3] = 255
	})
	return pixels
}
function refreshDressPreview() {
	if (donor.value) {
		const data = donorContext.createImageData(SKIN_SIZE, SKIN_SIZE)
		data.data.set(
			donorPartPreview(
				donor.value.pixels.data,
				donorModel.value,
				dressCategory.value,
				dressLayerMode.value,
				accessoryParts.value,
				!!donor.value.whole,
			),
		)
		donorContext.putImageData(data, 0, 0)
		donorRevision.value++
	}
	const base = ctx.getImageData(0, 0, SKIN_SIZE, SKIN_SIZE)
	if (donor.value?.whole) {
		dressContext.putImageData(donor.value.pixels, 0, 0)
		dressChanged.value = true
		dressRevision.value++
		return
	}
	if (donor.value) {
		const result = donor.value.accessory
			? addSkinAccessory(
					base.data,
					effectiveDonorPixels(),
					modelType(variant.value),
					donorModel.value,
					accessoryParts.value,
				)
			: composeSkinPart(
					base.data,
					effectiveDonorPixels(),
					modelType(variant.value),
					donorModel.value,
					dressCategory.value,
					dressLayerMode.value,
					accessoryParts.value,
				)
		dressChanged.value = result.some((pixel, i) => pixel !== base.data[i])
		base.data.set(result)
	} else dressChanged.value = false
	dressContext.putImageData(base, 0, 0)
	dressRevision.value++
}
async function applyDressPart() {
	if (
		busy.value ||
		donorLoading.value ||
		!dressHasPreview.value ||
		!donor.value ||
		donor.value.whole ||
		(donor.value.remoteSkin &&
			!canRemixMosaicary(donor.value.remoteSkin) &&
			!donor.value.remixAuthorized)
	)
		return
	// A temporary 3D preview is not a download. Count the file only after
	// the user explicitly applies this licensed donor part.
	if (donor.value.remoteSkin) {
		const selected = donor.value
		saving.value = true
		donorError.value = ''
		try {
			const bytes = await getMosaicaryPng(selected.remoteSkin!, 'download')
			const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: 'image/png' }))
			try {
				const downloaded = await imageData(url)
				if (downloaded.data.some((value, i) => value !== selected.pixels.data[i]))
					throw new Error(tr('dress-load-error'))
			} finally {
				URL.revokeObjectURL(url)
			}
			if (donor.value !== selected) return
		} catch (err) {
			donorError.value =
				err instanceof MosaicaryRateLimit ? tr('mosaicary-rate-limit') : tr('dress-load-error')
			return
		} finally {
			saving.value = false
		}
	}
	const previous = snapshot()
	remember(previous)
	outfit.value = recordOutfit(outfit.value, previous.pixels.data, {
		category: dressCategory.value,
		label: donor.value.label,
		preview: donor.value.preview,
		pixels: effectiveDonorPixels(),
		donorModel: donorModel.value,
		layer: dressLayerMode.value,
		additive: !!donor.value.accessory,
		accessoryParts:
			dressCategory.value === 'accessories' ? accessoryParts.value.slice() : undefined,
	})
	ctx.putImageData(dressContext.getImageData(0, 0, SKIN_SIZE, SKIN_SIZE), 0, 0)
	if (dressLayerMode.value !== 'base') outerVisible.value = true
	cancelDressPreview()
	dressApplied.value = true
	updated()
}

function removeDressPart(category: DressCategory) {
	if (busy.value) return
	const removed = removeOutfitCategory(outfit.value, category, modelType(variant.value))
	if (!removed) return
	cancelDressPreview()
	remember(snapshot())
	const pixels = ctx.createImageData(SKIN_SIZE, SKIN_SIZE)
	pixels.data.set(removed.pixels)
	ctx.putImageData(pixels, 0, 0)
	outfit.value = removed.state
	updated()
}

const variant = ref<SkinModel>('CLASSIC')
const layer = ref<SkinLayer>('base')
const outerVisible = ref(true)
const hiddenParts = ref<Record<SkinLayer, SkinPart[]>>({ base: [], outer: [] })
const lockedPart = ref<SkinPart | ''>('')
const grid = ref(true)
const atlasZoom = ref(10)
const view = ref<'split' | 'model' | 'texture'>('split')
const tool = ref<'brush' | 'auto-tone' | 'fill' | 'erase' | 'sample' | 'rotate'>('brush')
const color = ref('#a855f7')
const pixelAlpha = ref(255)
const opacity = computed({
	get: () => Math.round((pixelAlpha.value * 100) / 255),
	set: (percent: number) => {
		pixelAlpha.value = Math.round((Math.min(100, Math.max(0, percent)) * 255) / 100)
	},
})
const brushSize = ref(1)
const brushShape = ref<'square' | 'round'>('square')
const toneStrength = ref(16)
const symmetry = ref(false)
const mirrorMap = computed(() => createSkinMirrorMap(skinFaceMask(variant.value, layer.value)))
let toneStrokeSeed = 0
const error = ref('')
const loading = ref(true)
const saving = ref(false)
const saved = ref(false)
const savedLocally = ref(false)
const saveDialogOpen = ref(false)
const mediaOpen = ref(false)
const templateIndex = ref('')
const position = ref<Pixel>({ x: 8, y: 8 })
const palette = [
	'#f6e6d3',
	'#bf8b6b',
	'#875942',
	'#33243d',
	'#100d18',
	'#46316e',
	'#7427a6',
	'#a855f7',
	'#d8b4fe',
	'#f472b6',
	'#48c9c0',
	'#f7c85f',
]
const neutral = [215, 198, 232, 255]
const mask = computed(() =>
	skinFaceMask(variant.value, layer.value).map((region) => {
		const part = partForRegion(region)
		return part &&
			!hiddenParts.value[layer.value].includes(part) &&
			(!lockedPart.value || lockedPart.value === part)
			? region
			: 0
	}),
)

function togglePart(which: SkinLayer, part: SkinPart) {
	if (which === 'outer' && !outerVisible.value && layer.value !== 'outer') {
		hiddenParts.value = { ...hiddenParts.value, outer: SKIN_PARTS.filter((item) => item !== part) }
		outerVisible.value = true
		return
	}
	const hidden = hiddenParts.value[which]
	hiddenParts.value = {
		...hiddenParts.value,
		[which]: hidden.includes(part) ? hidden.filter((item) => item !== part) : [...hidden, part],
	}
	if (which === 'outer') outerVisible.value = true
}

function showAllParts() {
	hiddenParts.value = { base: [], outer: [] }
	outerVisible.value = true
}
function focusPart(part: SkinPart) {
	lockedPart.value = lockedPart.value === part ? '' : part
}
function changeAtlasZoom(amount: number) {
	atlasZoom.value = Math.max(4, Math.min(20, atlasZoom.value + amount))
}
const busy = computed(() => loading.value || saving.value)
const canApply = computed(() => !!props.accountId && props.accountId === props.activeAccountId)

type Snapshot = { pixels: ImageData; variant: SkinModel; outfit?: OutfitState }
const undoStack = shallowRef<Snapshot[]>([])
const redoStack = shallowRef<Snapshot[]>([])
const baseline = shallowRef<Snapshot>()
let before: Snapshot | undefined
let last: Pixel | undefined
let strokeChanged = false
let atlasPointer: number | undefined

function snapshot(): Snapshot {
	return {
		pixels: ctx.getImageData(0, 0, SKIN_SIZE, SKIN_SIZE),
		variant: variant.value,
		outfit: outfit.value,
	}
}
const dirty = computed(() => {
	if (!baseline.value || !revision.value) return false
	const current = snapshot()
	return (
		current.variant !== baseline.value.variant ||
		current.pixels.data.some((value, i) => value !== baseline.value!.pixels.data[i])
	)
})
function refreshAtlas() {
	const preview = atlas.value?.getContext('2d')
	if (!preview) return
	const pixels = ctx.getImageData(0, 0, SKIN_SIZE, SKIN_SIZE)
	for (let index = 0; index < mask.value.length; index++) {
		if (!mask.value[index]) pixels.data[index * 4 + 3] *= 0.36
	}
	preview.putImageData(pixels, 0, 0)
}
function updated() {
	saved.value = false
	savedLocally.value = false
	revision.value++
	refreshAtlas()
	if (editorMode.value === 'dress') refreshDressPreview()
}
function remember(previous: Snapshot) {
	undoStack.value = [...undoStack.value.slice(-49), previous]
	redoStack.value = []
}
function restore(state: Snapshot) {
	variant.value = state.variant
	outfit.value = state.outfit ?? {
		baseName: props.initialSkin?.name || tr(props.initialSkin ? 'original' : 'steve'),
		operations: [],
	}
	ctx.putImageData(state.pixels, 0, 0)
	updated()
}
function history(direction: 'undo' | 'redo') {
	if (busy.value) return
	if (editorMode.value === 'dress') cancelDressPreview()
	// Commit the current gesture before undoing it. Further pointer moves are
	// ignored until the user releases and starts a new stroke.
	endStroke()
	const from = direction === 'undo' ? undoStack : redoStack
	const to = direction === 'undo' ? redoStack : undoStack
	const item = from.value.at(-1)
	if (!item) return
	from.value = from.value.slice(0, -1)
	to.value = [...to.value, snapshot()]
	restore(item)
}
function changeModel(event: Event) {
	setSkinModel((event.target as HTMLSelectElement).value as SkinModel)
}
function setSkinModel(model: SkinModel) {
	if (variant.value === model) return
	cancelDressPreview()
	remember(snapshot())
	const pixels = ctx.getImageData(0, 0, SKIN_SIZE, SKIN_SIZE)
	resizeSkinArms(pixels.data, variant.value, model)
	ctx.putImageData(pixels, 0, 0)
	variant.value = model
	outfit.value = { baseName: tr('dress-custom-skin'), operations: [] }
	updated()
}
function rgba() {
	if (tool.value === 'erase') return layer.value === 'outer' ? [0, 0, 0, 0] : neutral
	return [1, 3, 5]
		.map((index) => parseInt(color.value.slice(index, index + 2), 16))
		.concat(layer.value === 'outer' ? pixelAlpha.value : 255)
}
function drawPixel(pixel: Pixel) {
	if (!before || busy.value) return
	position.value = pixel
	const region = mask.value[pixel.y * SKIN_SIZE + pixel.x]
	if (!region) {
		last = undefined
		return
	}
	const pixels = ctx.getImageData(0, 0, SKIN_SIZE, SKIN_SIZE)
	const paint = rgba()
	let changed = false
	if (tool.value === 'fill') {
		changed = fillSkinFace(pixels.data, mask.value, pixel, paint)
		if (symmetry.value) {
			const target = mirrorMap.value[pixel.y * SKIN_SIZE + pixel.x]
			if (target >= 0 && mask.value[target]) {
				changed =
					fillSkinFace(
						pixels.data,
						mask.value,
						{ x: target % SKIN_SIZE, y: Math.floor(target / SKIN_SIZE) },
						paint,
					) || changed
			}
		}
	} else {
		const start = last && mask.value[last.y * SKIN_SIZE + last.x] === region ? last : pixel
		const offsets = brushOffsets(brushSize.value, brushShape.value)
		function applyAt(index: number, shade: number[]) {
			if (!mask.value[index] || shade.every((value, i) => value === pixels.data[index * 4 + i]))
				return
			pixels.data.set(shade, index * 4)
			changed = true
		}
		visitLine(start, pixel, (x, y) => {
			for (const offset of offsets) {
				const px = x + offset.x
				const py = y + offset.y
				if (px < 0 || px >= SKIN_SIZE || py < 0 || py >= SKIN_SIZE) continue
				const index = py * SKIN_SIZE + px
				if (mask.value[index] !== region) continue
				const mirrored = symmetry.value ? mirrorMap.value[index] : -1
				// Canonical pair coordinates keep symmetric autotone pixels identical.
				const toneIndex = mirrored >= 0 && mask.value[mirrored] ? Math.min(index, mirrored) : index
				const shade =
					tool.value === 'auto-tone'
						? autoTonePixel(
								paint,
								toneIndex % SKIN_SIZE,
								Math.floor(toneIndex / SKIN_SIZE),
								toneStrokeSeed,
								toneStrength.value,
							)
						: paint
				applyAt(index, shade)
				if (mirrored >= 0 && mirrored !== index) applyAt(mirrored, shade)
			}
		})
	}
	last = pixel
	if (changed) {
		ctx.putImageData(pixels, 0, 0)
		strokeChanged = true
		updated()
	}
}
function startStroke(pixel: Pixel) {
	if (busy.value || before || editorMode.value === 'dress' || tool.value === 'rotate') return
	position.value = pixel
	if (tool.value === 'sample') {
		if (!mask.value[pixel.y * SKIN_SIZE + pixel.x]) return
		const [r, g, b, a] = ctx.getImageData(pixel.x, pixel.y, 1, 1).data
		if (a)
			color.value = '#' + [r, g, b].map((channel) => channel.toString(16).padStart(2, '0')).join('')
		if (layer.value === 'outer') pixelAlpha.value = a
		return
	}
	before = snapshot()
	toneStrokeSeed = (toneStrokeSeed + 1) >>> 0
	last = undefined
	strokeChanged = false
	drawPixel(pixel)
	if (tool.value === 'fill') endStroke()
}
function endStroke() {
	if (before && strokeChanged) {
		remember(before)
		outfit.value = { baseName: tr('dress-custom-skin'), operations: [] }
	}
	before = undefined
	last = undefined
	strokeChanged = false
}
function atlasPixel(event: PointerEvent): Pixel {
	const bounds = atlas.value!.getBoundingClientRect()
	const axis = (value: number) => Math.max(0, Math.min(63, Math.floor(value * SKIN_SIZE)))
	return {
		x: axis((event.clientX - bounds.left) / bounds.width),
		y: axis((event.clientY - bounds.top) / bounds.height),
	}
}
function startAtlas(event: PointerEvent) {
	if (event.button !== 0 || busy.value || atlasPointer !== undefined) return
	atlasPointer = event.pointerId
	atlas.value?.setPointerCapture(event.pointerId)
	startStroke(atlasPixel(event))
}
function moveAtlas(event: PointerEvent) {
	if (atlasPointer !== event.pointerId) return
	position.value = atlasPixel(event)
	drawPixel(position.value)
}
function endAtlas(event: PointerEvent) {
	if (atlasPointer !== event.pointerId) return
	atlasPointer = undefined
	endStroke()
}
function atlasKeys(event: KeyboardEvent) {
	if (busy.value) return
	const delta: Record<string, Pixel> = {
		ArrowLeft: { x: -1, y: 0 },
		ArrowRight: { x: 1, y: 0 },
		ArrowUp: { x: 0, y: -1 },
		ArrowDown: { x: 0, y: 1 },
	}
	const move = delta[event.key]
	if (move) {
		event.preventDefault()
		const clamp = (value: number) => Math.max(0, Math.min(63, value))
		position.value = { x: clamp(position.value.x + move.x), y: clamp(position.value.y + move.y) }
	} else if (event.key === ' ' || event.key === 'Enter') {
		event.preventDefault()
		startStroke(position.value)
		endStroke()
	}
}
async function imageData(url: string) {
	const image = new Image()
	image.src = url
	await image.decode()
	if (image.width !== 64 || image.height !== 64) throw new Error(tr('png-size'))
	const temporary = document.createElement('canvas')
	temporary.width = temporary.height = SKIN_SIZE
	const context = temporary.getContext('2d')!
	context.drawImage(image, 0, 0)
	return context.getImageData(0, 0, SKIN_SIZE, SKIN_SIZE)
}
async function replaceSkin(
	getSource: () => Promise<{ pixels: ImageData; variant: SkinModel }>,
	label = tr('dress-custom-skin'),
) {
	if (busy.value) return
	cancelDressPreview()
	loading.value = true
	error.value = ''
	try {
		const source = await getSource()
		remember(snapshot())
		restore({ ...source, outfit: { baseName: label, operations: [] } })
	} catch (err) {
		error.value = err instanceof Error ? err.message : tr('load-error')
	} finally {
		loading.value = false
	}
}
function useTemplate(skin?: Skin) {
	void replaceSkin(
		async () => ({
			pixels: await imageData(skin ? await get_normalized_skin_texture(skin) : steveSkin),
			variant: skin?.variant === 'SLIM' ? 'SLIM' : 'CLASSIC',
		}),
		skin?.name || tr(skin ? 'original' : 'steve'),
	)
}
function blankSkin() {
	void replaceSkin(async () => {
		const pixels = ctx.createImageData(SKIN_SIZE, SKIN_SIZE)
		skinFaceMask(variant.value, 'base').forEach((region, i) => {
			if (region) pixels.data.set(neutral, i * 4)
		})
		return { pixels, variant: variant.value }
	}, tr('blank'))
}
async function importSkin(event: Event) {
	const input = event.target as HTMLInputElement
	const file = input.files?.[0]
	input.value = ''
	if (!file) return
	await replaceSkin(async () => {
		if (!file.name.toLowerCase().endsWith('.png') || file.size > 2 * 1024 * 1024)
			throw new Error(tr('png-size'))
		const bytes = await normalize_skin_texture(new Uint8Array(await file.arrayBuffer()))
		const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: 'image/png' }))
		try {
			return { pixels: await imageData(url), variant: await determineModelType(url) }
		} finally {
			URL.revokeObjectURL(url)
		}
	}, file.name)
}
async function pngBytes() {
	const blob = await new Promise<Blob>((resolve, reject) =>
		texture.toBlob(
			(result) => (result ? resolve(result) : reject(new Error(tr('save-error')))),
			'image/png',
		),
	)
	return new Uint8Array(await blob.arrayBuffer())
}
async function exportSkin() {
	if (busy.value || dressHasPreview.value) return
	saving.value = true
	error.value = ''
	try {
		await export_skin_png(await pngBytes())
	} catch (err) {
		error.value = skin_error_message(err, tr('save-error'))
	} finally {
		saving.value = false
	}
}
async function saveSkin(apply: boolean) {
	if (busy.value || !canApply.value || dressHasPreview.value) return
	saveDialogOpen.value = false
	saving.value = true
	error.value = ''
	try {
		const bytes = await pngBytes()
		if (apply) await add_and_equip_custom_skin(bytes, variant.value, undefined, props.accountId)
		else await add_custom_skin(bytes, variant.value, props.accountId)
		baseline.value = snapshot()
		saved.value = true
		savedLocally.value = !apply
		emit('saved')
	} catch (err) {
		error.value = skin_error_message(err, tr('save-error'))
	} finally {
		saving.value = false
	}
}
function mayLeave() {
	return !saving.value && (!dirty.value || window.confirm(tr('discard')))
}
function openMediaStudio() {
	if (busy.value || donorLoading.value || dressHasPreview.value) return
	endStroke()
	mediaOpen.value = true
}
function close() {
	if (mediaOpen.value) return
	if (saveDialogOpen.value) {
		saveDialogOpen.value = false
		return
	}
	if (mayLeave()) emit('close')
}
function shortcuts(event: KeyboardEvent) {
	if (event.key === 'Escape' && saveDialogOpen.value) {
		saveDialogOpen.value = false
		return
	}
	if (
		!event.ctrlKey &&
		!event.metaKey &&
		!event.altKey &&
		!event.isComposing &&
		!event
			.composedPath()
			.some(
				(target) =>
					target instanceof HTMLElement &&
					!!target.closest('input, textarea, select, [role="textbox"]'),
			)
	) {
		const tools = {
			b: 'brush',
			a: 'auto-tone',
			f: 'fill',
			e: 'erase',
			i: 'sample',
			r: 'rotate',
		} as const
		const selected = tools[event.key.toLowerCase() as keyof typeof tools]
		if (selected && !busy.value && editorMode.value === 'paint') {
			tool.value = selected
			return
		}
	}
	if (
		event.defaultPrevented ||
		event.isComposing ||
		event.altKey ||
		!(event.ctrlKey || event.metaKey) ||
		event
			.composedPath()
			.some(
				(target) =>
					target instanceof HTMLElement &&
					(target.isContentEditable || target.closest('input, textarea, select, [role="textbox"]')),
			)
	)
		return
	const key = event.key.toLowerCase()
	const undoKey = event.code === 'KeyZ' || key === 'z'
	const redoKey = event.code === 'KeyY' || key === 'y'
	if (!undoKey && !redoKey) return
	event.preventDefault()
	history(redoKey || event.shiftKey ? 'redo' : 'undo')
}
function focusWorkshop(event: PointerEvent) {
	if (!(event.target instanceof Element)) return
	const control = event.target.closest(
		'input, textarea, select, button, a, [contenteditable], [tabindex]',
	)
	if (control && control !== workshop.value) return
	workshop.value?.focus({ preventScroll: true })
}
watch(
	[editorMode, dressSource, dressCategory],
	() => {
		catalogGroup.value = ''
		catalogSearch.value = ''
		catalogLimit.value = 30
		void refreshCatalog()
	},
	{ immediate: true },
)
watch([catalogSearch, catalogGroup], () => {
	catalogLimit.value = 30
})
watch([mask, view, editorMode], refreshAtlas, { flush: 'post' })
watch([dressLayer, donorModel, accessoryParts], () => {
	refreshDressPreview()
})
watch(saveDialogOpen, async (open) => {
	await nextTick()
	if (open) saveChoiceFirst.value?.focus()
	else saveTrigger.value?.focus()
})
watch(layer, (value) => {
	if (value === 'outer') outerVisible.value = true
})
onBeforeRouteLeave(mayLeave)
onMounted(async () => {
	void loadStevePreview()
	workshop.value?.focus({ preventScroll: true })
	try {
		const skin = props.initialSkin
		restore({
			pixels: await imageData(skin ? await get_normalized_skin_texture(skin) : steveSkin),
			variant: skin?.variant === 'SLIM' ? 'SLIM' : 'CLASSIC',
		})
	} catch {
		restore({ pixels: await imageData(steveSkin), variant: 'CLASSIC' })
		error.value = tr('load-error')
	} finally {
		baseline.value = snapshot()
		loading.value = false
	}
})
</script>

<template>
	<main
		ref="workshop"
		class="skin-workshop"
		tabindex="-1"
		@keydown="shortcuts"
		@pointerdown.capture="focusWorkshop"
	>
		<header class="workshop-header" :inert="saveDialogOpen">
			<div class="workshop-title">
				<button type="button" :disabled="saving" @click="close">← {{ tr('wardrobe') }}</button>
				<div>
					<small>BLOCKERA STUDIO</small>
					<h1>{{ tr('title') }}</h1>
				</div>
			</div>
			<div class="mode-switch segments" role="group" :aria-label="tr('workspace')">
				<button
					type="button"
					:disabled="busy"
					:aria-pressed="editorMode === 'dress'"
					@click="switchMode('dress')"
				>
					<SparklesIcon /> {{ tr('mode-dress') }}
				</button>
				<button
					type="button"
					:disabled="busy"
					:aria-pressed="editorMode === 'paint'"
					@click="switchMode('paint')"
				>
					<PaintbrushIcon /> {{ tr('mode-paint') }}
				</button>
			</div>
			<div class="workshop-actions">
				<input ref="upload" type="file" accept="image/png,.png" hidden @change="importSkin" />
				<button type="button" :disabled="busy" @click="upload?.click()">
					<UploadIcon /> {{ tr('import') }}
				</button>
				<button
					type="button"
					:disabled="busy || donorLoading || dressHasPreview"
					@click="openMediaStudio"
				>
					<ImageIcon /> {{ t('blockera.skin-media.title') }}
				</button>
				<button type="button" :disabled="busy || dressHasPreview" @click="exportSkin">
					<DownloadIcon /> {{ tr('export') }}
				</button>
				<button
					v-if="canApply"
					ref="saveTrigger"
					type="button"
					class="primary"
					:disabled="busy || dressHasPreview"
					@click="saveDialogOpen = true"
				>
					<SaveIcon /> {{ tr(saving ? 'saving' : 'save') }}
				</button>
			</div>
		</header>
		<p v-if="error" class="studio-error" role="alert">{{ error }}</p>
		<p v-else-if="saved" class="studio-success" role="status">
			{{ tr(savedLocally ? 'saved-local' : 'saved') }}
		</p>
		<div
			class="workshop-layout"
			:class="{ 'dress-layout': editorMode === 'dress' }"
			:inert="saveDialogOpen"
		>
			<aside v-if="editorMode === 'dress'" class="dress-nav tool-panel">
				<div class="wardrobe-nav-heading">
					<h2>{{ tr('wardrobe') }}</h2>
					<span class="wardrobe-count" :title="tr('dress-applied')">{{ outfitCount }}/5</span>
				</div>
				<div class="wardrobe-progress" aria-hidden="true">
					<span :style="{ width: outfitCount * 20 + '%' }" />
				</div>
				<div class="dress-categories" role="group" :aria-label="tr('dress-categories')">
					<template v-for="(category, index) in DRESS_CATEGORIES" :key="category">
						<div v-if="index === 0" class="wardrobe-section-label">{{ tr('dress-character') }}</div>
						<div v-if="index === 1" class="wardrobe-section-label">{{ tr('dress-preset') }}</div>
						<div
							class="wardrobe-row"
							:class="{
								selected: dressCategory === category,
								filled: category === 'base' || outfitSlots[category],
							}"
						>
							<button
								type="button"
								class="wardrobe-slot"
								:aria-pressed="dressCategory === category"
								:disabled="busy"
								@click="chooseCategory(category)"
							>
								<span class="category-index" aria-hidden="true">
									<CheckIcon v-if="category === 'base' || outfitSlots[category]" />
									<span v-else>{{ index + 1 }}</span>
								</span>
								<span class="wardrobe-icon">
									<img
										v-if="outfitSlots[category]?.preview"
										:src="outfitSlots[category]?.preview"
										alt=""
									/>
									<WardrobePartIcon v-else :category="category" />
								</span>
								<span class="wardrobe-slot-copy">
									<strong>{{ tr('dress-' + category) }}</strong>
									<span :class="{ equipped: category === 'base' || outfitSlots[category] }">
										{{
											outfitSlots[category]?.label ||
											(category === 'base' ? outfit.baseName : tr('dress-slot-empty'))
										}}
										<small
											v-if="category === 'accessories' && (outfitSlots[category]?.count ?? 0) > 1"
											>+{{ outfitSlots[category]!.count - 1 }}</small
										>
									</span>
								</span>
							</button>
							<button
								v-if="category !== 'base' && outfitSlots[category]"
								class="wardrobe-remove"
								type="button"
								:title="tr('dress-remove-part')"
								:aria-label="tr('dress-remove-part') + ': ' + tr('dress-' + category)"
								:disabled="busy"
								@click="removeDressPart(category)"
							>
								×
							</button>
						</div>
					</template>
				</div>
				<div class="wardrobe-model" role="group" :aria-label="tr('model')">
					<span>{{ tr('model') }}</span>
					<div class="wardrobe-model-options">
						<button
							v-for="model in ['CLASSIC', 'SLIM'] as const"
							:key="model"
							type="button"
							:disabled="busy"
							:aria-pressed="variant === model"
							@click="setSkinModel(model)"
						>
							{{ tr(model === 'CLASSIC' ? 'classic' : 'slim') }}
						</button>
					</div>
				</div>
				<label class="toggle wardrobe-toggle">
					<input v-model="outerVisible" type="checkbox" :disabled="busy" />
					<span class="wardrobe-switch" aria-hidden="true"></span>
					{{ tr('show-outer') }}
				</label>
				<div class="history-tools">
					<button
						type="button"
						:aria-label="tr('undo')"
						:title="tr('undo')"
						:disabled="busy || !undoStack.length"
						@click="history('undo')"
					>
						<UndoIcon />
					</button>
					<button
						type="button"
						:aria-label="tr('redo')"
						:title="tr('redo')"
						:disabled="busy || !redoStack.length"
						@click="history('redo')"
					>
						<RedoIcon />
					</button>
				</div>
			</aside>
			<aside v-else class="tool-panel">
				<h2>{{ tr('tools') }}</h2>
				<div class="tools">
					<button
						v-for="item in ['brush', 'auto-tone', 'fill', 'erase', 'sample', 'rotate'] as const"
						:key="item"
						type="button"
						:aria-pressed="tool === item"
						:title="`${tr(item)} · ${{ brush: 'B', 'auto-tone': 'A', fill: 'F', erase: 'E', sample: 'I', rotate: 'R' }[item]}`"
						:disabled="busy"
						@click="tool = item"
					>
						<PaintbrushIcon v-if="item === 'brush'" /><SparklesIcon
							v-else-if="item === 'auto-tone'"
						/><RotateClockwiseIcon v-else-if="item === 'rotate'" />
						<span v-else class="tool-symbol" aria-hidden="true">{{
							{ fill: '◩', erase: '▱', sample: '◉' }[item]
						}}</span
						>{{ tr(item) }}
						<kbd>{{
							{ brush: 'B', 'auto-tone': 'A', fill: 'F', erase: 'E', sample: 'I', rotate: 'R' }[
								item
							]
						}}</kbd>
					</button>
				</div>
				<label class="field"
					>{{ tr('brush-size')
					}}<select v-model.number="brushSize" :disabled="busy">
						<option v-for="size in [1, 2, 3, 4]" :key="size" :value="size">{{ size }} px</option>
					</select></label
				>
				<div class="segments brush-shapes">
					<button
						type="button"
						:disabled="busy"
						:aria-pressed="brushShape === 'square'"
						:aria-label="tr('brush-square')"
						:title="tr('brush-square')"
						@click="brushShape = 'square'"
					>
						□
					</button>
					<button
						type="button"
						:disabled="busy"
						:aria-pressed="brushShape === 'round'"
						:aria-label="tr('brush-round')"
						:title="tr('brush-round')"
						@click="brushShape = 'round'"
					>
						○
					</button>
				</div>
				<label class="toggle"
					><input v-model="symmetry" type="checkbox" :disabled="busy" /> {{ tr('symmetry') }}</label
				>
				<label v-if="tool === 'auto-tone'" class="field tone-control">
					<span>{{ tr('auto-tone-strength') }} · {{ toneStrength }}%</span>
					<input
						v-model.number="toneStrength"
						type="range"
						min="0"
						max="50"
						step="1"
						:disabled="busy"
					/>
					<small class="account-hint">{{ tr('auto-tone-hint') }}</small>
				</label>
				<label class="color-field"
					><input v-model="color" type="color" :disabled="busy" />{{ color.toUpperCase() }}</label
				>
				<label class="field opacity-control">
					<span>{{ tr('pixel-opacity') }} · {{ layer === 'base' ? 100 : opacity }}%</span>
					<div class="opacity-preview">
						<span
							:style="{ backgroundColor: color, opacity: (layer === 'base' ? 100 : opacity) / 100 }"
						/>
					</div>
					<input
						v-model.number="opacity"
						type="range"
						min="0"
						max="100"
						step="1"
						:disabled="busy || layer === 'base'"
					/>
					<small class="account-hint">{{
						tr(layer === 'base' ? 'pixel-opacity-base-hint' : 'pixel-opacity-outer-hint')
					}}</small>
				</label>
				<div class="swatches">
					<button
						v-for="swatch in palette"
						:key="swatch"
						type="button"
						:disabled="busy"
						:aria-label="swatch"
						:aria-pressed="color === swatch"
						:style="{ background: swatch }"
						@click="color = swatch"
					/>
				</div>
				<div class="history-tools">
					<button
						type="button"
						:aria-label="tr('undo')"
						:title="tr('undo')"
						:disabled="busy || !undoStack.length"
						@click="history('undo')"
					>
						<UndoIcon />
					</button>
					<button
						type="button"
						:aria-label="tr('redo')"
						:title="tr('redo')"
						:disabled="busy || !redoStack.length"
						@click="history('redo')"
					>
						<RedoIcon />
					</button>
				</div>
			</aside>
			<section class="workshop-canvas" :aria-label="tr('workspace')">
				<div v-if="editorMode === 'dress'" class="canvas-toolbar dress-preview-toolbar">
					<div
						v-if="hasDetailView"
						class="segments dress-camera-segments"
						role="group"
						:aria-label="tr('workspace')"
					>
						<button type="button" :aria-pressed="!dressFullView" @click="dressFullView = false">
							{{ tr('dress-' + dressCategory) }}
						</button>
						<button type="button" :aria-pressed="dressFullView" @click="dressFullView = true">
							{{ tr('dress-full-view') }}
						</button>
					</div>
					<strong v-else>{{ tr('dress-full-view') }}</strong>
					<span v-if="dressHasPreview" class="dress-status">{{ tr('dress-main-unchanged') }}</span>
					<span v-else-if="dressApplied" class="dress-status"
						><CheckIcon />{{ tr('dress-applied') }}</span
					>
					<span>64 × 64 · PNG</span>
				</div>
				<div v-else class="canvas-toolbar">
					<div class="segments">
						<button
							v-for="mode in ['split', 'model', 'texture'] as const"
							:key="mode"
							type="button"
							:aria-pressed="view === mode"
							@click="view = mode"
						>
							{{ tr(mode) }}
						</button>
					</div>
					<div class="canvas-toolbar-end">
						<div v-if="view !== 'model'" class="zoom-controls" :aria-label="tr('zoom')">
							<button
								type="button"
								:aria-label="tr('zoom-out')"
								:disabled="atlasZoom <= 4"
								@click="changeAtlasZoom(-2)"
							>
								−
							</button>
							<span>{{ atlasZoom }}×</span>
							<button
								type="button"
								:aria-label="tr('zoom-in')"
								:disabled="atlasZoom >= 20"
								@click="changeAtlasZoom(2)"
							>
								+
							</button>
						</div>
						<span>64 × 64 · PNG</span>
					</div>
				</div>
				<div class="canvas-panes" :class="{ split: visibleView === 'split' }">
					<div v-show="visibleView !== 'texture'" class="model-pane">
						<SkinPaintPreview
							:key="editorMode"
							:texture="activeTexture"
							:active="visibleView !== 'texture'"
							:revision="dressedRevision"
							:variant="displayVariant"
							:layer="layer"
							:show-outer="outerVisible || (editorMode === 'paint' && layer === 'outer')"
							:hidden-parts="editorMode === 'dress' ? { base: [], outer: [] } : hiddenParts"
							:locked-part="editorMode === 'dress' ? '' : lockedPart"
							:rotate="editorMode === 'dress' || tool === 'rotate'"
							:frame-category="editorMode === 'dress' ? dressFrame : undefined"
							:disabled="busy"
							@start="startStroke"
							@paint="drawPixel"
							@end="endStroke"
						/>
						<span class="pane-hint">{{ tr('rotate-hint') }}</span>
					</div>
					<div v-show="visibleView !== 'model'" class="atlas-pane">
						<div
							class="atlas-wrap"
							:class="{ grid }"
							:style="{ width: `${SKIN_SIZE * atlasZoom}px` }"
						>
							<canvas
								ref="atlas"
								width="64"
								height="64"
								tabindex="0"
								:aria-label="tr('atlas-label')"
								@keydown="atlasKeys"
								@pointerdown="startAtlas"
								@pointermove="moveAtlas"
								@pointerup="endAtlas"
								@pointercancel="endAtlas"
								@lostpointercapture="endAtlas"
							/>
							<span
								class="pixel-cursor"
								:style="{ left: `${(position.x * 100) / 64}%`, top: `${(position.y * 100) / 64}%` }"
								aria-hidden="true"
							/>
						</div>
					</div>
				</div>
				<footer v-if="editorMode === 'paint'" class="canvas-footer">
					<span
						>{{ tr(layer === 'base' ? 'base' : 'outer')
						}}<template v-if="lockedPart"> · {{ tr(lockedPart) }}</template></span
					><span>X {{ position.x }} · Y {{ position.y }}</span>
				</footer>
			</section>
			<aside v-if="editorMode === 'dress'" class="dress-catalog settings-panel">
				<header class="catalog-heading">
					<div>
						<h2>{{ tr('dress-' + dressCategory) }}</h2>
					</div>
					<input
						ref="donorInput"
						type="file"
						accept="image/png,.png"
						hidden
						@change="importDonor"
					/>
					<div class="catalog-actions">
						<template v-if="dressCategory === 'base'">
							<button type="button" :disabled="busy" @click="blankSkin">
								<SparklesIcon />{{ tr('blank') }}
							</button>
							<button
								v-if="initialSkin"
								type="button"
								:disabled="busy"
								@click="selectDonor(initialSkin)"
							>
								<UserIcon />{{ tr('original') }}
							</button>
						</template>
						<button
							type="button"
							:disabled="busy || donorLoading"
							:title="tr('dress-import')"
							@click="donorInput?.click()"
						>
							<UploadIcon />{{ tr('dress-import') }}
						</button>
					</div>
				</header>
				<div class="dress-source-tabs" role="group" :aria-label="tr('dress-source')">
					<button
						v-for="source in ['mosaicary', 'presets', 'catalog', 'saved', 'templates'] as const"
						:key="source"
						v-show="source !== 'catalog' || dressCategory !== 'base'"
						type="button"
						:aria-pressed="dressSource === source"
						:disabled="busy"
						@click="chooseSource(source)"
					>
						{{
							tr(
								source === 'mosaicary'
									? 'mosaicary-tab'
									: source === 'presets'
										? dressCategory === 'base'
											? 'mosaicary-open-collections'
											: 'dress-preset'
										: source === 'catalog'
											? 'dress-public-skins'
											: source === 'saved'
												? 'dress-saved'
												: 'templates',
							)
						}}
					</button>
				</div>
				<section v-if="donor" class="donor-preview-panel" :aria-label="tr('dress-donor-preview')">
					<h2>{{ tr('dress-donor-preview') }}</h2>
					<fieldset
						v-if="dressCategory === 'accessories' && !donor.whole"
						class="accessory-part-picker"
					>
						<legend>{{ tr('dress-accessory-parts') }}</legend>
						<div class="accessory-part-grid">
							<button
								v-for="part in SKIN_PARTS"
								:key="part"
								type="button"
								:aria-pressed="accessoryParts.includes(part)"
								:disabled="busy"
								@click="toggleAccessoryPart(part)"
							>
								{{ tr(part) }}
							</button>
						</div>
					</fieldset>
					<div class="donor-mannequin">
						<SkinPaintPreview
							:texture="donorCanvas"
							:active="true"
							:revision="donorRevision"
							:variant="donorModel"
							layer="outer"
							:show-outer="true"
							:hidden-parts="{ base: [], outer: [] }"
							:locked-part="donorOutline"
							:rotate="true"
							:disabled="busy"
							:frame-category="donorFrame"
						/>
					</div>
					<p class="donor-legend">
						{{ tr(donor.whole ? 'dress-donor-whole-hint' : 'dress-donor-highlight-hint') }}
					</p>
				</section>
				<div v-if="donor?.whole && donor.remoteSkin" class="dress-selection mosaicary-selection">
					<strong>{{ donor.remoteSkin.name }}</strong>
					<p class="account-hint">
						<span v-if="donor.remoteSkin.by">{{ donor.remoteSkin.by }} · </span>
						{{ donor.remoteSkin.license?.toUpperCase() || tr('mosaicary-whole-only') }}
						<button class="remote-source-link" type="button" @click="viewMosaicarySource">
							{{ tr('mosaicary-source-link') }} ↗
						</button>
					</p>
					<p class="account-hint">
						{{
							tr(
								canRemixMosaicary(donor.remoteSkin)
									? 'mosaicary-remix-allowed'
									: 'mosaicary-remix-restricted',
							)
						}}
					</p>
					<div class="dress-selection-actions">
						<button type="button" :disabled="busy" @click="remixMosaicaryPart">
							{{
								tr(
									canRemixMosaicary(donor.remoteSkin)
										? 'mosaicary-remix-part'
										: 'mosaicary-private-remix',
								)
							}}
						</button>
						<button
							type="button"
							class="primary"
							:disabled="busy || !canApply"
							@click="equipMosaicaryWhole"
						>
							{{ tr('mosaicary-equip-whole') }}
						</button>
						<button type="button" :disabled="busy" @click="cancelDressPreview">
							{{ tr('dress-cancel-preview') }}
						</button>
					</div>
					<p v-if="!canApply" class="account-hint">{{ tr('sign-in') }}</p>
					<p v-if="mosaicaryEquipped" role="status" class="account-hint">
						{{ tr('mosaicary-equipped') }}
					</p>
				</div>
				<div v-else-if="donor" class="dress-selection" :class="{ compact: donor.preset }">
					<strong>{{ donor.label }}</strong>
					<p v-if="donor.remoteSkin" class="account-hint">
						{{ tr('mosaicary-attribution') }}
						<button class="remote-source-link" type="button" @click="viewMosaicarySource">
							{{ tr('mosaicary-source-link') }} ↗
						</button>
					</p>
					<button
						v-if="donor.remoteSkin"
						type="button"
						:disabled="busy"
						@click="restoreMosaicaryWhole"
					>
						{{ tr('dress-full-view') }}
					</button>
					<label v-if="!donor.preset" class="field"
						>{{ tr('dress-donor-model')
						}}<select v-model="donorModel" :disabled="donor.preset || !!donor.remoteSkin || busy">
							<option value="CLASSIC">{{ tr('classic') }}</option>
							<option value="SLIM">{{ tr('slim') }}</option>
						</select></label
					>
					<label v-if="!donor.preset" class="field"
						>{{ tr('layer') }}
						<select
							v-if="dressCategory !== 'base' && dressCategory !== 'accessories' && !donor.preset"
							v-model="dressLayer"
							:disabled="busy"
						>
							<option value="both">{{ tr('dress-layer-both') }}</option>
							<option value="base">{{ tr('base') }}</option>
							<option value="outer">{{ tr('outer') }}</option>
						</select>
						<span v-else>{{ tr(dressLayerMode) }}</span>
					</label>

					<p v-if="!donor.preset || donor.accessory" class="account-hint">
						{{
							tr(
								dressCategory === 'accessories' && !accessoryParts.length
									? 'dress-no-parts'
									: dressHasPreview
										? donor.accessory
											? 'dress-accessory-selected-add'
											: dressCategory === 'accessories'
												? 'dress-accessory-selected-replace'
												: 'dress-preview-hint'
										: 'dress-no-changes',
							)
						}}
					</p>
					<div class="dress-selection-actions">
						<button type="button" :disabled="busy" @click="cancelDressPreview">
							{{ tr('dress-cancel-preview') }}
						</button>
						<button
							type="button"
							class="primary"
							:disabled="busy || !dressHasPreview"
							@click="applyDressPart"
						>
							<CheckIcon />{{ tr('dress-apply-part') }}
						</button>
					</div>
				</div>
				<p v-else-if="donorLoading" role="status" class="account-hint">{{ tr('dress-loading') }}</p>
				<MosaicaryCatalog
					v-if="dressSource === 'mosaicary'"
					:part="dressCategory"
					:busy="busy || donorLoading"
					:selected-id="donor?.remoteSkin?.id"
					@select="selectMosaicarySkin"
					@fallback="chooseSource('presets')"
				/>
				<template v-else-if="isCatalog">
					<div class="catalog-filters">
						<label class="catalog-search">
							<SearchIcon aria-hidden="true" />
							<input
								v-model="catalogSearch"
								type="search"
								:placeholder="tr('dress-catalog-search')"
								:aria-label="tr('dress-catalog-search')"
							/>
						</label>
						<select v-model="catalogGroup" :aria-label="tr('dress-catalog-filter')">
							<option value="">{{ tr('dress-catalog-all') }}</option>
							<option v-for="group in catalogGroups" :key="group" :value="group">
								{{ tr('dress-group-' + group) }}
							</option>
						</select>
					</div>
					<p v-if="catalogLoading" class="account-hint" role="status">{{ tr('dress-loading') }}</p>
					<p v-else-if="catalogError" class="studio-error" role="alert">
						{{ tr('dress-load-error') }}
						<button type="button" @click="refreshCatalog">{{ tr('dress-catalog-retry') }}</button>
					</p>
					<template v-else>
						<p class="catalog-count">
							{{ t(namespace + 'dress-catalog-count', { count: filteredCatalog.length }) }}
						</p>
						<div class="dress-item-grid catalog-grid">
							<button
								v-for="item in visibleCatalog"
								:key="item.id"
								type="button"
								class="dress-item catalog-item"
								:title="
									item.source ? item.source.name + ' · ' + item.source.license : 'Mint · CC0-1.0'
								"
								:aria-pressed="donor?.id === 'catalog:' + item.id"
								:disabled="busy || donorLoading"
								@click="selectCatalogItem(item)"
							>
								<span class="catalog-preview" :data-part="dressCategory">
									<img :src="catalogPreviewUrl(item)" alt="" loading="lazy" decoding="async" />
								</span>
								<span>{{ item.name }}</span>
							</button>
							<template
								v-if="
									dressSource === 'presets' &&
									dressCategory === 'base' &&
									!catalogSearch &&
									!catalogGroup
								"
							>
								<button
									v-for="preset in dressPresets"
									:key="preset.id"
									type="button"
									class="dress-item"
									:aria-pressed="donor?.id === 'preset:' + preset.id"
									:disabled="busy"
									@click="selectPreset(preset)"
								>
									<img :src="presetImages[preset.id]" alt="" /><span>{{
										tr('dress-preset-' + preset.id)
									}}</span>
								</button>
							</template>
						</div>
						<p v-if="!filteredCatalog.length" class="account-hint">
							{{ tr('dress-catalog-empty') }}
						</p>
						<button
							v-if="visibleCatalog.length < filteredCatalog.length"
							type="button"
							class="catalog-more"
							@click="catalogLimit += 30"
						>
							{{ tr('dress-catalog-more') }}
						</button>
					</template>
				</template>
				<div v-else class="dress-item-grid">
					<button
						v-if="dressSource === 'templates'"
						type="button"
						class="dress-item"
						:aria-pressed="donor?.id === 'steve'"
						:disabled="busy"
						@click="selectDonor()"
					>
						<img :src="stevePreview" alt="" /><span>{{ tr('steve') }}</span>
					</button>
					<button
						v-for="skin in availableDonors"
						:key="skin.texture_key + skin.variant"
						type="button"
						class="dress-item"
						:aria-pressed="donor?.id === skin.texture_key + ':' + skin.variant"
						:disabled="busy"
						@click="selectDonor(skin)"
					>
						<img v-if="donorImage?.(skin)" :src="donorImage?.(skin)" alt="" /><UserIcon v-else />
						<span>{{ skin.name || tr(dressSource === 'saved' ? 'dress-saved' : 'standard') }}</span>
					</button>
				</div>
				<p v-if="dressSource === 'saved' && !availableDonors.length" class="account-hint">
					{{ tr('dress-no-saved') }}
				</p>
				<p v-if="donorError" class="studio-error" role="alert">{{ donorError }}</p>
				<div class="dress-finish">
					<h2>{{ tr('dress-finish') }}</h2>
					<p class="account-hint">{{ tr('dress-finish-hint') }}</p>
					<button
						type="button"
						class="dress-media-button"
						:disabled="busy || donorLoading || dressHasPreview"
						@click="openMediaStudio"
					>
						<ImageIcon />
						<span
							><strong>{{ t('blockera.skin-media.title') }}</strong
							><small>{{ t('blockera.skin-media.subtitle') }}</small></span
						>
					</button>
					<slot name="dress-finish" :texture="texture" :revision="revision" :variant="variant" />
				</div>
				<p v-if="!canApply" class="account-hint">
					{{ tr(accountId ? 'account-changed' : 'sign-in') }}
				</p>
			</aside>
			<aside v-else class="settings-panel">
				<h2>{{ tr('parameters') }}</h2>
				<label class="field"
					>{{ tr('model')
					}}<select :value="variant" :disabled="busy" @change="changeModel">
						<option value="CLASSIC">{{ tr('classic') }}</option>
						<option value="SLIM">{{ tr('slim') }}</option>
					</select></label
				>
				<label class="field"
					>{{ tr('layer')
					}}<select v-model="layer" :disabled="busy">
						<option value="base">{{ tr('base') }}</option>
						<option value="outer">{{ tr('outer') }}</option>
					</select></label
				>
				<label class="toggle"
					><input v-model="outerVisible" type="checkbox" :disabled="layer === 'outer'" />
					{{ tr('show-outer') }}</label
				>
				<label class="toggle"><input v-model="grid" type="checkbox" /> {{ tr('grid') }}</label>
				<section class="parts-panel">
					<h2>{{ tr('body-parts') }}</h2>
					<div class="part-list" role="group" :aria-label="tr('body-parts')">
						<div class="part-list-heading">
							<span>{{ tr('focus-part') }}</span
							><span>{{ tr('base') }}</span
							><span>{{ tr('outer') }}</span>
						</div>
						<div v-for="part in SKIN_PARTS" :key="part" class="part-row">
							<button
								type="button"
								class="part-name"
								:aria-pressed="lockedPart === part"
								:disabled="busy"
								@click="focusPart(part)"
							>
								{{ tr(part) }}
							</button>
							<button
								v-for="which in ['base', 'outer'] as const"
								:key="which"
								type="button"
								class="part-visibility"
								:aria-label="`${tr(which)} · ${tr(part)}`"
								:aria-pressed="
									!hiddenParts[which].includes(part) && (which === 'base' || outerVisible)
								"
								:disabled="busy"
								@click="togglePart(which, part)"
							>
								{{
									!hiddenParts[which].includes(part) && (which === 'base' || outerVisible)
										? '●'
										: '○'
								}}
							</button>
						</div>
					</div>
					<p class="account-hint">{{ tr('parts-hint') }}</p>
					<button v-if="lockedPart" type="button" @click="lockedPart = ''">
						{{ tr('all-parts') }}
					</button>
					<button type="button" :disabled="busy" @click="showAllParts">
						{{ tr('show-all-parts') }}
					</button>
				</section>
				<div class="templates">
					<h2>{{ tr('templates') }}</h2>
					<div class="template-tiles">
						<button type="button" :disabled="busy" @click="useTemplate()">
							<img :src="steveSkin" alt="" />{{ tr('steve') }}</button
						><button type="button" :disabled="busy" @click="blankSkin">
							<span aria-hidden="true">+</span>{{ tr('blank') }}
						</button>
					</div>
					<button
						v-if="initialSkin"
						type="button"
						:disabled="busy"
						@click="useTemplate(initialSkin)"
					>
						{{ tr('original') }}
					</button>
					<label v-if="templates.length" class="field"
						>{{ tr('standard')
						}}<select
							v-model="templateIndex"
							:disabled="busy"
							@change="templateIndex !== '' && useTemplate(templates[Number(templateIndex)])"
						>
							<option value="">{{ tr('choose') }}</option>
							<option
								v-for="(skin, index) in templates"
								:key="skin.texture_key + skin.variant"
								:value="String(index)"
							>
								{{ skin.name || tr('standard') }} ·
								{{ tr(skin.variant === 'SLIM' ? 'slim' : 'classic') }}
							</option>
						</select></label
					>
				</div>
				<p v-if="!canApply" class="account-hint">
					{{ tr(accountId ? 'account-changed' : 'sign-in') }}
				</p>
			</aside>
		</div>
		<SkinMediaStudio
			v-if="mediaOpen"
			:texture="texture"
			:variant="variant"
			:revision="revision"
			:name="playerName"
			@close="mediaOpen = false"
		/>
		<div v-if="saveDialogOpen" class="save-backdrop" @click.self="saveDialogOpen = false">
			<section
				class="save-dialog"
				role="dialog"
				aria-modal="true"
				:aria-label="tr('save-options-title')"
			>
				<h2>{{ tr('save-options-title') }}</h2>
				<p>{{ tr('save-copy-hint') }}</p>
				<button ref="saveChoiceFirst" type="button" @click="saveSkin(false)">
					<SaveIcon /><span
						><strong>{{ tr('save-to-wardrobe') }}</strong
						><small>{{ tr('save-to-wardrobe-hint') }}</small></span
					>
				</button>
				<button type="button" class="primary" @click="saveSkin(true)">
					<SaveIcon /><span
						><strong>{{ tr('apply') }}</strong
						><small>{{ tr('save-and-apply-hint') }}</small></span
					>
				</button>
				<button type="button" class="save-cancel" @click="saveDialogOpen = false">
					{{ tr('cancel') }}
				</button>
			</section>
		</div>
	</main>
</template>

<style scoped>
.skin-workshop {
	padding: 1.25rem clamp(1rem, 2vw, 2rem) 2rem;
	display: grid;
	gap: 1rem;
	color: #f5effe;
	position: relative;
}
.workshop-header,
.tool-panel,
.settings-panel,
.workshop-canvas {
	background: #101521;
}
.workshop-header {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 1rem;
	flex-wrap: wrap;
	padding: 1rem 1.15rem;
	border-bottom: 1px solid #d8b4fe26;
	background: #101521;
}
.workshop-title,
.workshop-actions,
.history-tools,
.segments {
	display: flex;
	align-items: center;
	gap: 0.45rem;
	flex-wrap: wrap;
}
.workshop-title {
	gap: 1rem;
}
.workshop-title small {
	font-size: 0.65rem;
	font-weight: 800;
	color: #c99cf9;
	letter-spacing: 0.12em;
}
h1,
h2,
p {
	margin: 0;
}
h1,
h2 {
	color: #f5effe;
	font-weight: 750;
}
h1 {
	font-size: 1.45rem;
	line-height: 1.25;
}
h2 {
	font-size: 0.86rem;
}
button,
select {
	border: 1px solid #d8b4fe29;
	border-radius: 0.55rem;
	background: #1a2030;
	color: #eee8f8;
	font: inherit;
}
button {
	min-height: 2.2rem;
	padding: 0.42rem 0.65rem;
	display: inline-flex;
	gap: 0.4rem;
	align-items: center;
	justify-content: center;
	cursor: pointer;
}
button:hover:not(:disabled) {
	background: #2c2142;
}
button:disabled {
	opacity: 0.5;
	cursor: default;
}
button[aria-pressed='true'],
button.primary {
	background: #7535d5;
	border-color: transparent;
	color: #fff;
}
button:focus-visible,
select:focus-visible,
canvas:focus-visible,
input:focus-visible {
	outline: 2px solid #d8b4fe;
	outline-offset: 2px;
}
button svg {
	width: 1rem;
	height: 1rem;
	flex: none;
}
.workshop-layout {
	display: grid;
	grid-template-columns: clamp(10.75rem, 13vw, 13.5rem) minmax(0, 1fr) clamp(15.25rem, 19vw, 20rem);
	gap: 0.75rem;
	align-items: start;
}
.tool-panel,
.settings-panel {
	padding: 0.95rem;
	display: grid;
	gap: 0.7rem;
	min-width: 0;
	border-top: 1px solid #d8b4fe26;
}
.tools {
	display: grid;
	gap: 0.35rem;
}
.tools button {
	justify-content: flex-start;
	min-height: 2.65rem;
	font-size: 0.88rem;
	background: transparent;
	border-color: transparent;
}
.tools button[aria-pressed='true'] {
	background: #7535d53d;
	box-shadow: inset 3px 0 #b775f0;
}
.tools kbd {
	margin-left: auto;
	color: #aa9bbd;
	font: 0.7rem monospace;
}
.tool-symbol {
	width: 1rem;
	text-align: center;
}
.field {
	display: grid;
	gap: 0.35rem;
	font-size: 0.76rem;
	color: #c8bad9;
}
select {
	padding: 0.42rem;
	min-width: 0;
	width: 100%;
}
.color-field {
	display: flex;
	align-items: center;
	gap: 0.35rem;
	font: 0.73rem monospace;
}
.opacity-control input {
	width: 100%;
	accent-color: #b775f0;
}
.opacity-preview {
	height: 1.15rem;
	overflow: hidden;
	border-radius: 0.3rem;
	background: repeating-conic-gradient(#796b8c 0 25%, #292337 0 50%) 0 0 / 12px 12px;
}
.opacity-preview span {
	width: 100%;
	height: 100%;
	display: block;
}
.accessory-part-picker {
	margin: 0;
	min-width: 0;
	padding: 0;
	border: 0;
}
.accessory-part-picker legend {
	color: #c8bad9;
	font-size: 0.75rem;
	margin-bottom: 0.35rem;
}
.accessory-part-grid {
	display: grid;
	grid-template-columns: repeat(2, minmax(0, 1fr));
	gap: 0.3rem;
}
.accessory-part-grid button {
	font-size: 0.72rem;
	white-space: normal;
}
.donor-preview-panel {
	display: grid;
	gap: 0.45rem;
	min-width: 0;
}
.donor-mannequin {
	height: clamp(12rem, 26vh, 17rem);
	position: relative;
	overflow: hidden;
	border: 1px solid #d8b4fe35;
	border-radius: 0.6rem;
	background: radial-gradient(ellipse at center, #27203e, #0b101b 70%);
}
.donor-legend {
	font-size: 0.72rem;
	color: #cdb9e2;
	display: flex;
	align-items: flex-start;
	gap: 0.4rem;
}
.donor-legend::before {
	content: '';
	width: 0.62rem;
	height: 0.62rem;
	border-radius: 0.15rem;
	background: #c084fc;
	flex-shrink: 0;
	margin-top: 0.2rem;
}
.color-field input {
	width: 1.85rem;
	height: 1.85rem;
	padding: 0;
	border: 0;
	background: transparent;
}
.swatches {
	display: grid;
	grid-template-columns: repeat(4, 1fr);
	gap: 0.28rem;
}
.swatches button {
	min-height: 0;
	aspect-ratio: 1;
	padding: 0;
	border-radius: 0.35rem;
}
.swatches button[aria-pressed='true'] {
	outline: 2px solid #f6eaff;
	outline-offset: 1px;
}
.workshop-canvas {
	min-width: 0;
	overflow: hidden;
	border-top: 1px solid #d8b4fe26;
}
.canvas-toolbar,
.canvas-footer {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 0.4rem;
	flex-wrap: wrap;
	padding: 0.6rem;
	font-size: 0.73rem;
	color: #c8bad9;
}
.canvas-toolbar {
	border-bottom: 1px solid #d8b4fe20;
}
.canvas-toolbar button {
	font-size: 0.78rem;
}
.canvas-toolbar-end,
.zoom-controls {
	display: inline-flex;
	align-items: center;
	gap: 0.45rem;
}
.zoom-controls button {
	min-width: 1.8rem;
	min-height: 1.8rem;
	padding: 0;
}
.zoom-controls span {
	min-width: 2.4rem;
	text-align: center;
}
.canvas-panes {
	display: grid;
	height: clamp(22rem, 47vh, 37rem);
	min-height: 0;
}
.canvas-panes.split {
	grid-template-columns: 1fr 1fr;
}
.model-pane {
	position: relative;
	min-width: 0;
	min-height: 0;
	overflow: hidden;
	background: radial-gradient(ellipse at 50% 44%, #302048, #0b101b 68%);
}
.pane-hint {
	position: absolute;
	bottom: 0.7rem;
	left: 0;
	right: 0;
	text-align: center;
	font-size: 0.68rem;
	color: #c8bad9;
	pointer-events: none;
}
.atlas-pane {
	display: flex;
	align-items: safe center;
	justify-content: safe center;
	padding: 0.75rem;
	min-width: 0;
	background: #080c15;
	overflow: auto;
}
.atlas-wrap {
	aspect-ratio: 1;
	flex: 0 0 auto;
	position: relative;
	background: repeating-conic-gradient(#272034 0 25%, #161220 0 50%) 50% / 12.5% 12.5%;
	box-shadow: 0 0 0 1px #c99cf94d;
}
.atlas-wrap canvas {
	width: 100%;
	height: 100%;
	display: block;
	image-rendering: pixelated;
	cursor: crosshair;
	touch-action: none;
}
.atlas-wrap.grid::after {
	content: '';
	position: absolute;
	inset: 0;
	pointer-events: none;
	background:
		linear-gradient(to right, #aaa0c42e 1px, transparent 1px),
		linear-gradient(to bottom, #aaa0c42e 1px, transparent 1px);
	background-size: calc(100% / 64) calc(100% / 64);
}
.pixel-cursor {
	position: absolute;
	width: calc(100% / 64);
	height: calc(100% / 64);
	outline: 1px solid white;
	display: none;
	pointer-events: none;
}
.atlas-wrap:focus-within .pixel-cursor {
	display: block;
}
.canvas-footer {
	border-top: 1px solid #d8b4fe20;
}
.toggle {
	display: flex;
	align-items: center;
	gap: 0.3rem;
	font-size: 0.75rem;
	color: #d8cae5;
}
.toggle input {
	accent-color: #9a53db;
}
.templates {
	border-top: 1px solid #d8b4fe20;
	padding-top: 0.65rem;
	display: grid;
	gap: 0.55rem;
}
.parts-panel {
	border-top: 1px solid #d8b4fe20;
	padding-top: 0.75rem;
	display: grid;
	gap: 0.65rem;
}
.part-list {
	display: grid;
	gap: 0.15rem;
}
.part-list-heading,
.part-row {
	display: grid;
	grid-template-columns: minmax(0, 1fr) 3.2rem 3.2rem;
	align-items: center;
	gap: 0.2rem;
}
.part-list-heading {
	font-size: 0.72rem;
	color: #a49ab3;
}
.part-list-heading span:not(:first-child) {
	text-align: center;
}
.part-row {
	border-bottom: 1px solid #d8b4fe16;
}
.part-row button {
	min-height: 2rem;
	border-color: transparent;
	background: transparent;
}
.part-name {
	justify-content: flex-start;
	font-size: 0.76rem;
}
.part-name[aria-pressed='true'] {
	color: #f5effe;
	box-shadow: inset 2px 0 #b775f0;
}
.part-visibility {
	font-size: 1rem;
}
.part-visibility[aria-pressed='true'] {
	color: #b775f0;
}
.part-visibility[aria-pressed='false'] {
	color: #626473;
}
.part-row button:hover:not(:disabled) {
	background: #ffffff10;
}
.template-tiles {
	display: grid;
	grid-template-columns: 1fr 1fr;
	gap: 0.35rem;
}
.template-tiles button {
	flex-direction: column;
	font-size: 0.72rem;
	padding: 0.35rem;
}
.template-tiles img,
.template-tiles span {
	width: 2rem;
	height: 2rem;
	image-rendering: pixelated;
	display: grid;
	place-items: center;
}
.template-tiles span {
	font-size: 1.4rem;
	color: #d5a9ff;
}
.account-hint,
.studio-error {
	color: #dfc9f4;
	font-size: 0.76rem;
	line-height: 1.4;
}
.studio-success {
	border: 1px solid #9d64d775;
	background: #211633;
	border-radius: 0.6rem;
	padding: 0.65rem;
	color: #e9d5ff;
}
.studio-error {
	border: 1px solid #ec789c55;
	background: #3c1c33;
	border-radius: 0.6rem;
	padding: 0.65rem;
}
.save-backdrop {
	position: fixed;
	z-index: 100;
	inset: 0;
	display: grid;
	place-items: center;
	background: #050711b8;
}
.save-dialog {
	display: grid;
	gap: 0.65rem;
	width: min(26rem, calc(100vw - 2rem));
	padding: 1.3rem;
	border: 1px solid #d8b4fe36;
	border-radius: 0.8rem;
	background: #141a29;
	box-shadow: 0 24px 60px #0009;
}
.save-dialog p,
.save-dialog small {
	color: #aa9bbd;
	font-size: 0.76rem;
}
.save-dialog button:not(.save-cancel) {
	justify-content: flex-start;
	gap: 0.7rem;
	padding: 0.75rem;
	text-align: left;
}
.save-dialog button span {
	display: grid;
	gap: 0.2rem;
}
.save-dialog .save-cancel {
	justify-self: end;
	border-color: transparent;
	background: transparent;
}
.mode-switch {
	background: #090d17;
	border: 1px solid #d8b4fe26;
	border-radius: 0.65rem;
	padding: 0.25rem;
}
.mode-switch button {
	border-color: transparent;
	background: transparent;
	min-width: 6rem;
}
.mode-switch button[aria-pressed='true'] {
	background: #7535d5;
	color: white;
}
.workshop-layout.dress-layout {
	grid-template-columns: minmax(12rem, 14rem) minmax(0, 0.9fr) minmax(24rem, 1.1fr);
}
.dress-layout .canvas-panes {
	height: clamp(27rem, 60vh, 42rem);
}
.dress-layout .model-pane {
	background: radial-gradient(ellipse at 50% 42%, #20283a 0%, #111522 55%, #0a0d16 100%);
}
.dress-nav {
	padding: 0.8rem 0.65rem;
	gap: 0.55rem;
	border: 1px solid #252b3b;
	border-radius: 0.55rem;
	background: #111522;
}
.wardrobe-nav-heading {
	display: flex;
	align-items: center;
	justify-content: space-between;
	padding-inline: 0.3rem;
}
.wardrobe-count {
	color: #a7adbd;
	font-size: 0.72rem;
	font-variant-numeric: tabular-nums;
}
.wardrobe-progress {
	height: 3px;
	border-radius: 2px;
	overflow: hidden;
	background: #242a3a;
	margin: 0 0.3rem 0.35rem;
}
.wardrobe-progress span {
	display: block;
	height: 100%;
	background: #a855f7;
	transition: width 180ms ease;
}
.dress-categories {
	display: grid;
	gap: 0.18rem;
}
.wardrobe-section-label {
	color: #939bad;
	font-size: 0.68rem;
	font-weight: 650;
	padding: 0.5rem 0.35rem 0.18rem;
	letter-spacing: 0.02em;
}
.wardrobe-row {
	position: relative;
	display: flex;
	align-items: stretch;
	min-width: 0;
	border-radius: 0.4rem;
	border: 1px solid transparent;
}
.wardrobe-row.selected {
	background: #24203a;
	border-color: #6a438e;
}
.wardrobe-row.selected::before {
	position: absolute;
	content: '';
	left: -1px;
	inset-block: 0.5rem;
	width: 3px;
	background: #bc87ff;
	border-radius: 3px;
}
.dress-categories .wardrobe-slot {
	flex: 1;
	min-width: 0;
	min-height: 3.35rem;
	justify-content: start;
	gap: 0.45rem;
	padding: 0.35rem;
	text-align: left;
	font-size: 0.78rem;
	background: transparent;
	border: 0;
	border-radius: 0.35rem;
	color: #e0e3ec;
}
.dress-categories .wardrobe-slot:hover:not(:disabled) {
	background: #ffffff08;
}
.category-index {
	flex: none;
	display: grid;
	place-items: center;
	width: 1.1rem;
	height: 1.1rem;
	font-size: 0.66rem;
	font-variant-numeric: tabular-nums;
	color: #909aae;
	border: 1px solid #394156;
	border-radius: 0.25rem;
	background: #171d2b;
}
.wardrobe-row.selected .category-index,
.wardrobe-row.filled .category-index {
	color: #f5eaff;
	background: #8047c6;
	border-color: #a976e9;
}
.category-index svg {
	width: 0.7rem;
	height: 0.7rem;
}
.wardrobe-icon {
	display: grid;
	place-items: center;
	flex: 0 0 2.45rem;
	height: 2.7rem;
	border: 1px solid #394155;
	border-radius: 0.35rem;
	background: #191f2c;
	overflow: hidden;
}
.wardrobe-icon :deep(svg) {
	width: 1.65rem;
	height: 2.15rem;
}
.wardrobe-icon img {
	width: 100%;
	height: 100%;
	object-fit: contain;
	image-rendering: pixelated;
}
.wardrobe-slot-copy {
	min-width: 0;
	display: grid;
	gap: 0.2rem;
	flex: 1;
}
.wardrobe-slot-copy strong {
	font-size: 0.78rem;
	font-weight: 650;
	line-height: 1.2;
	overflow-wrap: anywhere;
}
.wardrobe-slot-copy > span {
	font-size: 0.7rem;
	color: #8892a6;
	overflow: hidden;
	text-overflow: ellipsis;
	white-space: nowrap;
}
.wardrobe-slot-copy > span.equipped {
	color: #d3b6ff;
}
.wardrobe-slot-copy small {
	color: #e3c9ff;
}
.dress-categories .wardrobe-remove {
	flex: none;
	align-self: center;
	min-height: 1.65rem;
	width: 1.5rem;
	padding: 0;
	margin-right: 0.15rem;
	border: 0;
	background: transparent;
	color: #a4adbf;
	font-size: 1.1rem;
}
.dress-categories .wardrobe-remove:hover {
	color: #fca5a5;
	background: #fca5a514;
}
@media (prefers-reduced-motion: reduce) {
	.wardrobe-progress span {
		transition: none;
	}
}
.catalog-heading {
	display: flex;
	align-items: start;
	justify-content: space-between;
	gap: 0.5rem;
	flex-wrap: wrap;
}
.catalog-actions {
	display: flex;
	flex-wrap: wrap;
	align-items: center;
	gap: 0.35rem;
}
.wardrobe-model {
	display: grid;
	gap: 0.35rem;
	font-size: 0.75rem;
	color: #bfc3d1;
}
.wardrobe-model-options {
	display: grid;
	grid-template-columns: repeat(2, minmax(0, 1fr));
	gap: 0.2rem;
	padding: 0.2rem;
	background: #0e121f;
	border: 1px solid #343a50;
	border-radius: 0.55rem;
}
.wardrobe-model-options button {
	min-width: 0;
	min-height: 2rem;
	padding: 0.25rem 0.25rem;
	font-size: 0.69rem;
	line-height: 1.15;
	border-color: transparent;
	background: transparent;
}
.wardrobe-model-options button[aria-pressed='true'] {
	background: #62319c;
	color: #fff;
}
.wardrobe-toggle {
	position: relative;
	gap: 0.5rem;
	min-height: 2rem;
	cursor: pointer;
}
.wardrobe-toggle input {
	position: absolute;
	opacity: 0;
	width: 1px;
	height: 1px;
}
.wardrobe-switch {
	flex: none;
	width: 2rem;
	height: 1.15rem;
	display: inline-flex;
	align-items: center;
	padding: 2px;
	background: #363e51;
	border-radius: 1rem;
}
.wardrobe-switch::before {
	content: '';
	width: 0.85rem;
	height: 0.85rem;
	border-radius: 50%;
	background: #e9e4f2;
	transform: translateX(0);
	transition: transform 0.16s;
}
.wardrobe-toggle input:checked + .wardrobe-switch {
	background: #8b42d8;
}
.wardrobe-toggle input:checked + .wardrobe-switch::before {
	transform: translateX(0.85rem);
}
.wardrobe-toggle input:focus-visible + .wardrobe-switch {
	outline: 2px solid #d8b4fe;
	outline-offset: 3px;
}
@media (prefers-reduced-motion: reduce) {
	.wardrobe-switch::before {
		transition: none;
	}
}
.catalog-heading h2 {
	font-size: 1.15rem;
}
.catalog-heading button {
	font-size: 0.72rem;
}
.dress-source-tabs {
	display: flex;
	flex-wrap: wrap;
	gap: 0.35rem;
}
.dress-source-tabs {
	padding: 0.25rem;
	background: #0e121f;
	border: 1px solid #272e40;
	border-radius: 0.6rem;
	gap: 0.2rem;
}
.dress-source-tabs button {
	font-size: 0.77rem;
	flex: 1 1 auto;
	min-height: 2.2rem;
	background: transparent;
	border-color: transparent;
	border-radius: 0.35rem;
}
.dress-source-tabs button[aria-pressed='true'] {
	background: #6534a1;
	color: #fff;
}
.catalog-actions button {
	font-size: 0.74rem;
	flex: 0 1 auto;
	min-height: 1.85rem;
	padding: 0.25rem 0.55rem;
	border-color: #363d50;
	background: #181e2b;
}
.dress-item-grid {
	display: grid;
	grid-template-columns: repeat(auto-fill, minmax(min(100%, 7.5rem), 1fr));
	gap: 0.45rem;
	max-height: 20rem;
	overflow-y: auto;
	padding: 0.15rem;
}
.catalog-filters {
	display: flex;
	flex-wrap: wrap;
	gap: 0.45rem;
}
.catalog-search {
	display: flex;
	align-items: center;
	flex: 1 1 8rem;
	gap: 0.4rem;
	border: 1px solid #d8b4fe29;
	border-radius: 0.55rem;
	background: #1a2030;
	padding: 0 0.45rem;
	min-width: 0;
}
.catalog-search svg {
	width: 1rem;
	height: 1rem;
	flex-shrink: 0;
	color: #b6a3d2;
}
.catalog-search:focus-within {
	border-color: #b282f2;
	box-shadow: 0 0 0 2px #a855f72a;
}
.catalog-search input {
	appearance: none;
	background: transparent;
	border: 0 !important;
	outline: 0 !important;
	box-shadow: none !important;
	color: #eee8f8;
	padding: 0.5rem 0;
	min-width: 0;
	width: 100%;
	font: inherit;
}
.catalog-filters select {
	flex: 0 1 11rem;
	min-width: 0;
	padding: 0.4rem;
}
.catalog-count {
	color: #b6a3d2;
	font-size: 0.73rem;
}
.catalog-grid {
	grid-template-columns: repeat(auto-fill, minmax(min(100%, 7.5rem), 1fr));
	max-height: clamp(22rem, 49vh, 35rem);
}
.catalog-grid .catalog-item {
	min-height: 10.1rem;
	padding: 0.3rem 0.3rem 0.65rem;
}
.catalog-preview {
	display: block;
	width: 100%;
	height: 8rem;
	overflow: hidden;
	border-radius: 0.3rem;
}
.catalog-preview[data-part='head'] img {
	transform: scale(1.7);
	transform-origin: 50% 0%;
}
.catalog-preview[data-part='top'] img {
	transform: scale(1.27);
	transform-origin: 50% 42%;
}
.catalog-preview[data-part='pants'] img {
	transform: scale(1.5);
	transform-origin: 50% 77%;
}
.catalog-preview[data-part='shoes'] img {
	transform: scale(1.8);
	transform-origin: 50% 100%;
}
.catalog-grid .catalog-item img {
	max-width: 100%;
	height: 8rem;
	width: 100%;
	object-fit: contain;
	image-rendering: auto;
}
.catalog-more {
	width: 100%;
	justify-content: center;
	font-size: 0.77rem;
}
.dress-item {
	flex-direction: column;
	align-items: center;
	gap: 0.45rem;
	min-width: 0;
	min-height: 8rem;
	padding: 0.6rem 0.3rem;
	background: #191f2c;
	text-align: center;
	font-size: 0.75rem;
}
.dress-item[aria-pressed='true'] {
	background: #29233c;
	border-color: #c084fc;
	box-shadow: 0 0 0 1px #c084fc55;
}
.dress-item span {
	overflow-wrap: anywhere;
}
.dress-item img {
	width: 100%;
	max-width: 5rem;
	height: 5rem;
	object-fit: contain;
	image-rendering: pixelated;
}
.dress-item img.texture-thumbnail {
	object-fit: none;
	object-position: 0 0;
	image-rendering: pixelated;
}
.dress-item svg {
	width: 2rem;
	height: 2rem;
	color: #b6a3d2;
}
.dress-selection {
	display: grid;
	gap: 0.6rem;
	border: 1px solid #d8b4fe36;
	border-radius: 0.75rem;
	padding: 0.8rem;
	background: #17192a;
}
.dress-selection.compact {
	display: flex;
	align-items: center;
	gap: 0.6rem;
	flex-wrap: wrap;
	padding: 0.5rem;
	background: #1b2030;
	border-color: #3d3457;
}
.dress-selection.compact strong {
	flex: 1;
	min-width: 6rem;
}
.dress-selection.compact .dress-selection-actions {
	flex: 1 1 12rem;
}
.dress-selection.compact .account-hint {
	order: 2;
	flex-basis: 100%;
	margin: 0;
}
.dress-selection strong {
	overflow-wrap: anywhere;
	font-size: 0.85rem;
}
.dress-selection-actions {
	display: flex;
	flex-wrap: wrap;
	gap: 0.4rem;
}
.dress-selection-actions button {
	flex: 1;
	font-size: 0.75rem;
}
.dress-preview-toolbar strong {
	font-size: 0.82rem;
	color: #f1e8fb;
}
.dress-status {
	color: #e9d5ff;
	border: 1px solid #c084fc55;
	background: #a855f71c;
	padding: 0.35rem 0.55rem;
	border-radius: 0.4rem;
	display: inline-flex;
	gap: 0.35rem;
	align-items: center;
}
.dress-status svg {
	width: 0.95rem;
	height: 0.95rem;
}
.dress-media-button {
	width: 100%;
	text-align: left;
	justify-content: flex-start;
	padding: 0.75rem;
	border-color: #b985ef70;
	background: linear-gradient(110deg, #201735, #161c2b);
}
.dress-media-button svg {
	flex: 0 0 1.3rem;
}
.dress-media-button span {
	display: grid;
	gap: 0.25rem;
	min-width: 0;
}
.dress-media-button small {
	font-size: 0.72rem;
	color: #c1b4d7;
	white-space: normal;
}
.tone-control input[type='range'] {
	width: 100%;
	accent-color: #c084fc;
}
.brush-shapes {
	display: flex;
	gap: 0.35rem;
}
.brush-shapes button {
	flex: 1;
	font-size: 1.1rem;
}
.dress-finish {
	border-top: 1px solid #d8b4fe26;
	padding-top: 0.65rem;
	display: grid;
	gap: 0.35rem;
}
@media (max-width: 1100px) {
	.workshop-layout.dress-layout {
		grid-template-columns: 13.5rem minmax(0, 1fr);
	}
	.dress-layout .dress-catalog {
		grid-column: 1 / -1;
	}
	.dress-layout .canvas-panes {
		height: clamp(22rem, 46vh, 32rem);
	}
}
@media (max-width: 700px) {
	.workshop-layout.dress-layout {
		grid-template-columns: minmax(0, 1fr);
	}
	.dress-nav .dress-categories {
		grid-template-columns: repeat(2, minmax(0, 1fr));
	}
	.wardrobe-section-label {
		grid-column: 1 / -1;
	}
	.wardrobe-row {
		min-width: 0;
	}
	.dress-layout .dress-catalog {
		grid-column: auto;
	}
}
@media (max-width: 950px) {
	.workshop-layout {
		grid-template-columns: 8rem minmax(0, 1fr);
	}
	.settings-panel {
		grid-column: 1 / -1;
	}
}
@media (max-width: 620px) {
	.workshop-layout,
	.canvas-panes.split {
		grid-template-columns: 1fr;
	}
	.tools {
		grid-template-columns: repeat(2, 1fr);
	}
	.model-pane {
		min-height: 20rem;
	}
}

.remote-source-link {
	background: transparent;
	border: 0;
	padding: 0.15rem;
	color: #c6adff;
	font-size: inherit;
	text-decoration: underline;
}
.mosaicary-selection {
	border-color: #7862ab;
}
</style>
