import {
	partForRegion,
	resizeSkinArms,
	SKIN_SIZE,
	skinFaceMask,
	type SkinLayer,
	type SkinPart,
	SKIN_PARTS,
} from './skin-paint.ts'
import type { SkinModel } from './skins.ts'

export const DRESS_CATEGORIES = ['base', 'head', 'top', 'pants', 'shoes', 'accessories'] as const
export type DressCategory = (typeof DRESS_CATEGORIES)[number]
export type DressLayer = SkinLayer | 'both'
type KnownModel = Exclude<SkinModel, 'UNKNOWN'>

function matchesCategory(category: DressCategory, layer: SkinLayer, region: number, index: number) {
	const part = partForRegion(region)
	if (!part) return false
	if (category === 'base') return layer === 'base'
	if (category === 'accessories') return layer === 'outer'
	if (category === 'head') return part === 'head'
	if (category === 'top') return ['torso', 'right-arm', 'left-arm'].includes(part)
	if (part !== 'right-leg' && part !== 'left-leg') return false
	// Separate the lower four rows and sole from the trouser UVs. Top and bottom
	// are independent faces, so neither the sole nor a trouser cuff leaks.
	const face = (region - 1) % 6
	if (face === 0) return category === 'pants'
	if (face === 1) return category === 'shoes'
	const sideTop = part === 'right-leg' ? (layer === 'base' ? 20 : 36) : 52
	const shoe = Math.floor(index / SKIN_SIZE) >= sideTop + 8
	return category === 'shoes' ? shoe : !shoe
}

export function dressLayerMask(
	model: KnownModel,
	category: DressCategory,
	layer: SkinLayer,
	accessoryParts: readonly SkinPart[] = SKIN_PARTS,
): Uint8Array {
	return skinFaceMask(model, layer).map((region, index) =>
		matchesCategory(category, layer, region, index) &&
		(category !== 'accessories' || accessoryParts.includes(partForRegion(region)!))
			? region
			: 0,
	)
}

/** Copy one logical wardrobe part without touching another part, layer, or UV padding. */
export function composeSkinPart(
	target: Uint8ClampedArray,
	donor: Uint8ClampedArray,
	targetModel: KnownModel,
	donorModel: KnownModel,
	category: DressCategory,
	layer: DressLayer,
	accessoryParts: readonly SkinPart[] = SKIN_PARTS,
): Uint8ClampedArray {
	const length = SKIN_SIZE * SKIN_SIZE * 4
	if (target.length !== length || donor.length !== length)
		throw new Error('Expected two 64 × 64 RGBA skins')
	const result = target.slice()
	const aligned = donor.slice()
	resizeSkinArms(aligned, donorModel, targetModel)
	const layers: SkinLayer[] =
		category === 'base'
			? ['base']
			: category === 'accessories'
				? ['outer']
				: layer === 'both'
					? ['base', 'outer']
					: [layer]
	for (const which of layers) {
		const mask = dressLayerMask(targetModel, category, which, accessoryParts)
		for (let index = 0; index < mask.length; index++) {
			if (!mask[index]) continue
			const pixel = index * 4
			result.set(aligned.subarray(pixel, pixel + 4), pixel)
		}
	}
	return result
}

export const DRESS_PRESETS = [
	{ id: 'base-light', category: 'base', colors: ['#f1c8b1', '#d59f83', '#533a34', '#8ba6a2'] },
	{ id: 'base-medium', category: 'base', colors: ['#b77d57', '#925d42', '#412d2c', '#9d83c7'] },
	{ id: 'base-dark', category: 'base', colors: ['#6c422f', '#523126', '#241e28', '#8faba8'] },
	{ id: 'violet', category: 'top', colors: ['#543083', '#7b47af', '#ae77df', '#382047'] },
	{ id: 'onyx', category: 'top', colors: ['#191c2d', '#2c3047', '#686d87', '#11131d'] },
	{ id: 'jeans', category: 'pants', colors: ['#293650', '#3c5275', '#637a9b', '#1d263b'] },
	{ id: 'boots', category: 'shoes', colors: ['#292539', '#423b54', '#837393', '#15121d'] },
	{ id: 'cap', category: 'head', colors: ['#5b3789', '#8e56c0', '#d2a4f6', '#342046'] },
	{ id: 'hood', category: 'head', colors: ['#32234e', '#563679', '#9d77c3', '#20152f'] },
] as const
export type DressPreset = (typeof DRESS_PRESETS)[number]

function rgb(hex: string) {
	return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).concat(255)
}

/** Original small pixel-art overlays, designed specifically for classic/slim Minecraft UVs. */
export function presetPixels(preset: DressPreset, model: KnownModel) {
	const data = new Uint8ClampedArray(SKIN_SIZE * SKIN_SIZE * 4)
	const mask = dressLayerMask(model, preset.category, preset.category === 'base' ? 'base' : 'outer')
	const palette = preset.colors.map(rgb)
	const ranges = new Map<number, { left: number; top: number; right: number; bottom: number }>()
	mask.forEach((face, i) => {
		if (!face) return
		const x = i % SKIN_SIZE
		const y = Math.floor(i / SKIN_SIZE)
		const old = ranges.get(face)
		ranges.set(
			face,
			old
				? {
						left: Math.min(old.left, x),
						top: Math.min(old.top, y),
						right: Math.max(old.right, x),
						bottom: Math.max(old.bottom, y),
					}
				: { left: x, top: y, right: x, bottom: y },
		)
	})
	mask.forEach((region, i) => {
		if (!region) return
		const x = i % SKIN_SIZE
		const y = Math.floor(i / SKIN_SIZE)
		const bounds = ranges.get(region)!
		const face = (region - 1) % 6
		const part = partForRegion(region)
		const u = x - bounds.left
		const v = y - bounds.top
		const width = bounds.right - bounds.left + 1
		const height = bounds.bottom - bounds.top + 1
		let shade = (x * 7 + y * 13 + region * 3) % 11 === 0 ? 1 : 0
		if (face === 1 || face === 5 || v === height - 1) shade = 3
		if (preset.category === 'base') {
			// Original pixel character: hair, two eyes, a simple tee, trousers and shoes.
			let color = palette[0]
			if (part === 'head') {
				color =
					face === 0 || (face >= 2 && v < 2) || (face !== 3 && face >= 2 && v < 6)
						? palette[2]
						: palette[shade === 3 ? 1 : 0]
				if (face === 3 && v === 4 && (u === 2 || u === 5)) color = rgb('#f7efe6')
				if (face === 3 && v === 5 && (u === 2 || u === 5)) color = palette[2]
				if (face === 3 && v === 6 && (u === 3 || u === 4)) color = palette[1]
			} else if (part === 'torso') {
				color = palette[3]
				if (face === 3 && v <= 1 && u >= 2 && u <= 5) color = palette[0]
			} else if (part?.endsWith('arm')) {
				color = face === 0 || (face >= 2 && v < 4) ? palette[3] : palette[shade === 3 ? 1 : 0]
			} else {
				color = rgb(v >= 9 || face === 1 ? '#282332' : shade === 1 ? '#4c4a60' : '#38384b')
			}
			data.set(color, i * 4)
			return
		}
		if (preset.category === 'top') {
			if (part?.endsWith('arm') && face >= 2 && v >= height - 2) {
				if (v === height - 1) return // open sleeve hem, show hand
				shade = 2
			}
			if (part === 'torso' && face === 3 && u === Math.floor(width / 2)) shade = 2 // zipper
			if (part === 'torso' && face === 3 && v >= 7 && (u === 1 || u === width - 2)) shade = 3
		} else if (preset.id === 'cap') {
			if (face === 1 || (face >= 2 && v > 2)) return // open face; upper cap only
			if (face === 3 && v === 2) shade = 2
		} else if (preset.id === 'hood') {
			if (face === 1 || (face === 3 && v >= 2 && u > 0 && u < width - 1)) return // exposed face
			if (face === 3) shade = 2
		} else if (preset.category === 'shoes') {
			if (v === height - 1 || face === 1) shade = 3
			else if (face === 3 && u > 0 && u < width - 1 && v % 2 === 0) shade = 2
		} else if (preset.category === 'pants') {
			if (u === 0 || u === width - 1) shade = 1
			if (face === 3 && v === 1 && u > 0 && u < width - 1) shade = 2
		}
		data.set(palette[shade], i * 4)
	})
	return data
}

/** Layer a transparent accessory over an existing outfit without erasing any
 * of the other clothing. Donor masks are authored for the outer UV layer. */
export function addSkinAccessory(
	target: Uint8ClampedArray,
	donor: Uint8ClampedArray,
	targetModel: KnownModel,
	donorModel: KnownModel,
	accessoryParts: readonly SkinPart[] = SKIN_PARTS,
): Uint8ClampedArray {
	const length = SKIN_SIZE * SKIN_SIZE * 4
	if (target.length !== length || donor.length !== length)
		throw new Error('Expected two 64 × 64 RGBA skins')
	const result = target.slice()
	const aligned = donor.slice()
	resizeSkinArms(aligned, donorModel, targetModel)
	const mask = dressLayerMask(targetModel, 'accessories', 'outer', accessoryParts)
	for (let pixel = 0; pixel < mask.length; pixel++) {
		const i = pixel * 4
		if (!mask[pixel] || !aligned[i + 3]) continue
		result.set(aligned.subarray(i, i + 4), i)
	}
	return result
}

/** Candidate accessory pixels from a full donor: the outer face bands and
 * collar only. Never copy the donor's base body, sleeves, or trouser overlay. */
export function extractAccessoryOverlay(
	donor: Uint8ClampedArray,
	model: KnownModel,
): Uint8ClampedArray {
	if (donor.length !== SKIN_SIZE * SKIN_SIZE * 4) throw new Error('Expected a 64 × 64 RGBA skin')
	const result = new Uint8ClampedArray(donor.length)
	const mask = skinFaceMask(model, 'outer')
	for (let pixel = 0; pixel < mask.length; pixel++) {
		const part = partForRegion(mask[pixel])
		const face = (mask[pixel] - 1) % 6
		const y = Math.floor(pixel / SKIN_SIZE)
		if (face < 2) continue
		const headDetail = part === 'head' && y >= 10 && y <= 14
		const collar = part === 'torso' && y >= 36 && y <= 39
		if (!headDetail && !collar) continue
		const offset = pixel * 4
		result.set(donor.subarray(offset, offset + 4), offset)
	}
	return result
}

/** Donor mannequin preserves every selected pixel; the rest of the base
 * silhouette is dimmed for context, and unrelated outer clothing is hidden.
 * This display-only texture is never committed or exported. */
export function donorPartPreview(
	donor: Uint8ClampedArray,
	model: KnownModel,
	category: DressCategory,
	layer: DressLayer,
	accessoryParts: readonly SkinPart[] = SKIN_PARTS,
	whole = false,
) {
	if (whole) return donor.slice()
	const result = donor.slice()
	const base = skinFaceMask(model, 'base')
	const outer = skinFaceMask(model, 'outer')
	const baseSelection = dressLayerMask(model, category, 'base', accessoryParts)
	const outerSelection = dressLayerMask(model, category, 'outer', accessoryParts)
	for (let pixel = 0; pixel < base.length; pixel++) {
		const i = pixel * 4
		const baseSelected =
			category !== 'accessories' &&
			(category === 'base' || layer !== 'outer') &&
			baseSelection[pixel]
		const outerSelected =
			category !== 'base' &&
			(category === 'accessories' || layer !== 'base') &&
			outerSelection[pixel]
		if (baseSelected || outerSelected) continue
		if (outer[pixel]) result.fill(0, i, i + 4)
		else if (base[pixel]) {
			const gray = Math.round(
				(donor[i] * 0.2126 + donor[i + 1] * 0.7152 + donor[i + 2] * 0.0722) * 0.38 + 25,
			)
			result.set([gray, gray, gray, 255], i)
		}
	}
	return result
}
