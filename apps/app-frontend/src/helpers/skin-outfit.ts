import {
	addSkinAccessory,
	composeSkinPart,
	type DressCategory,
	type DressLayer,
} from './skin-dress.ts'

import type { SkinPart } from './skin-paint.ts'

type Model = 'CLASSIC' | 'SLIM'

export interface OutfitOperation {
	category: DressCategory
	label: string
	preview?: string
	pixels: Uint8ClampedArray
	donorModel: Model
	layer: DressLayer
	additive: boolean
	accessoryParts?: readonly SkinPart[]
}

export interface OutfitState {
	baseName: string
	original?: Uint8ClampedArray
	operations: OutfitOperation[]
}

export function recordOutfit(
	state: OutfitState,
	before: Uint8ClampedArray,
	operation: OutfitOperation,
): OutfitState {
	return {
		baseName: state.baseName,
		original: state.original ?? before.slice(),
		operations: [
			...state.operations,
			{
				...operation,
				pixels: operation.pixels.slice(),
				accessoryParts: operation.accessoryParts?.slice(),
			},
		],
	}
}

export function outfitSelection(state: OutfitState, category: DressCategory) {
	const entries = state.operations.filter((operation) => operation.category === category)
	const latest = entries.at(-1)
	return latest
		? { label: latest.label, preview: latest.preview, count: entries.length }
		: undefined
}

/** Replay from the original texture so removing a garment cannot erase a
 * later overlapping accessory, or cause a removed accessory to reappear. */
export function removeOutfitCategory(state: OutfitState, category: DressCategory, model: Model) {
	if (!state.original || category === 'base') return undefined
	const operations = state.operations.filter((operation) => operation.category !== category)
	if (operations.length === state.operations.length) return undefined
	let pixels: Uint8ClampedArray = state.original.slice()
	for (const op of operations) {
		pixels = op.additive
			? addSkinAccessory(pixels, op.pixels, model, op.donorModel, op.accessoryParts)
			: composeSkinPart(
					pixels,
					op.pixels,
					model,
					op.donorModel,
					op.category,
					op.layer,
					op.accessoryParts,
				)
	}
	return {
		pixels,
		state: { baseName: state.baseName, original: state.original, operations },
	}
}
