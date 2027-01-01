import { expect, test } from 'vitest'

import { composeSkinPart, addSkinAccessory, dressLayerMask } from './skin-dress'
import {
	recordOutfit,
	removeOutfitCategory,
	outfitSelection,
	type OutfitState,
} from './skin-outfit'

const original = new Uint8ClampedArray(64 * 64 * 4)
const pixel = dressLayerMask('CLASSIC', 'top', 'outer').findIndex(Boolean) * 4
function overlay(r: number) {
	const data = original.slice()
	data.set([r, 12, 34, 255], pixel)
	return data
}
const base: OutfitState = { baseName: 'Steve', operations: [] }

test('remove an earlier garment while preserving a later overlapping accessory', () => {
	const shirt = overlay(100)
	const accessory = overlay(200)
	const state = recordOutfit(base, original, {
		category: 'top',
		label: 'Shirt',
		pixels: shirt,
		donorModel: 'CLASSIC',
		layer: 'outer',
		additive: false,
	})
	const dressed = composeSkinPart(original, shirt, 'CLASSIC', 'CLASSIC', 'top', 'outer')
	const both = recordOutfit(state, dressed, {
		category: 'accessories',
		label: 'Scarf',
		pixels: accessory,
		donorModel: 'CLASSIC',
		layer: 'outer',
		additive: true,
	})
	expect(outfitSelection(both, 'top')?.label).toBe('Shirt')
	const removed = removeOutfitCategory(both, 'top', 'CLASSIC')!
	expect(removed.pixels).toEqual(addSkinAccessory(original, accessory, 'CLASSIC', 'CLASSIC'))
	expect(outfitSelection(removed.state, 'top')).toBeUndefined()
	expect(outfitSelection(removed.state, 'accessories')?.label).toBe('Scarf')
	expect(removeOutfitCategory(removed.state, 'accessories', 'CLASSIC')!.pixels).toEqual(original)
})

test('removing an earlier accessory never resurrects it after removing a newer shirt', () => {
	const accessory = overlay(100)
	const shirt = overlay(200)
	const one = recordOutfit(base, original, {
		category: 'accessories',
		label: 'Scarf',
		pixels: accessory,
		donorModel: 'CLASSIC',
		layer: 'outer',
		additive: true,
	})
	const two = recordOutfit(one, accessory, {
		category: 'top',
		label: 'Shirt',
		pixels: shirt,
		donorModel: 'CLASSIC',
		layer: 'outer',
		additive: false,
	})
	const removed = removeOutfitCategory(two, 'accessories', 'CLASSIC')!
	expect(removed.pixels).toEqual(shirt)
	expect(removeOutfitCategory(removed.state, 'top', 'CLASSIC')!.pixels).toEqual(original)
	expect(one.operations).toHaveLength(1)
	expect(two.operations).toHaveLength(2)
	expect(base.operations).toHaveLength(0)
})

test('full skin accessory extraction preserves just the outer head detail and collar', async () => {
	const { extractAccessoryOverlay } = await import('./skin-dress')
	const { skinFaceMask, partForRegion } = await import('./skin-paint')
	const filled = new Uint8ClampedArray(64 * 64 * 4).fill(255)
	for (const model of ['CLASSIC', 'SLIM'] as const) {
		const part = extractAccessoryOverlay(filled, model)
		const mask = skinFaceMask(model, 'outer')
		let selected = 0
		for (let i = 0; i < mask.length; i++) {
			const y = Math.floor(i / 64)
			const region = partForRegion(mask[i])
			const face = (mask[i] - 1) % 6
			const eligible =
				face >= 2 &&
				((region === 'head' && y >= 10 && y <= 14) || (region === 'torso' && y >= 36 && y <= 39))
			expect(part[i * 4 + 3]).toBe(eligible ? 255 : 0)
			if (eligible) selected++
		}
		expect(selected).toBeGreaterThan(0)
	}
})

test('replay/removal keeps the exact selected limb mask of an accessory operation', () => {
	const original = overlay(20)
	const donor = overlay(120)
	const leftLeg = ['left-leg'] as const
	const selectedPixel =
		dressLayerMask('CLASSIC', 'accessories', 'outer', leftLeg).findIndex(Boolean) * 4
	donor.set([12, 34, 56, 127], selectedPixel)
	const first = recordOutfit(base, original, {
		category: 'accessories',
		label: 'One leg',
		pixels: donor,
		donorModel: 'CLASSIC',
		layer: 'outer',
		additive: false,
		accessoryParts: leftLeg,
	})
	const dressed = composeSkinPart(
		original,
		donor,
		'CLASSIC',
		'CLASSIC',
		'accessories',
		'outer',
		leftLeg,
	)
	const second = recordOutfit(first, dressed, {
		category: 'top',
		label: 'Shirt',
		pixels: overlay(200),
		donorModel: 'CLASSIC',
		layer: 'outer',
		additive: false,
	})
	expect(dressed[selectedPixel + 3]).toBe(127)
	expect(removeOutfitCategory(second, 'top', 'CLASSIC')?.pixels).toEqual(dressed)
})
