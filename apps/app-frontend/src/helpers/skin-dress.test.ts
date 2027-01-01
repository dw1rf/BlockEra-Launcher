import assert from 'node:assert/strict'
import test from 'node:test'
import {
	composeSkinPart,
	addSkinAccessory,
	DRESS_CATEGORIES,
	DRESS_PRESETS,
	dressLayerMask,
	presetPixels,
} from './skin-dress.ts'
import { resizeSkinArms, skinFaceMask } from './skin-paint.ts'

function data(seed: number) {
	return new Uint8ClampedArray(Array.from({ length: 64 * 64 * 4 }, (_, i) => (seed + i * 37) % 256))
}
for (const target of ['CLASSIC', 'SLIM'] as const) {
	for (const from of ['CLASSIC', 'SLIM'] as const) {
		for (const category of DRESS_CATEGORIES) {
			test('exact UV selection ' + target + '/' + from + '/' + category, () => {
				const original = data(17)
				const donor = data(41)
				const preserved = donor.slice()
				const aligned = donor.slice()
				resizeSkinArms(aligned, from, target)
				const composed = composeSkinPart(original, donor, target, from, category, 'both')
				const base = dressLayerMask(target, category, 'base')
				const outer = dressLayerMask(target, category, 'outer')
				let changed = 0
				for (let pixel = 0; pixel < 4096; pixel++) {
					const mask =
						category === 'base'
							? base[pixel]
							: category === 'accessories'
								? outer[pixel]
								: base[pixel] || outer[pixel]
					const i = 4 * pixel
					assert.deepEqual(composed.slice(i, i + 4), (mask ? aligned : original).slice(i, i + 4))
					if (mask) changed++
				}
				assert.ok(changed > 0)
				assert.deepEqual(donor, preserved, 'donor is immutable')
				assert.deepEqual(original, data(17), 'current skin does not mutate during preview')
			})
		}
	}
}
test('pants and shoes partition both complete leg UVs without overlap', () => {
	for (const model of ['CLASSIC', 'SLIM'] as const) {
		for (const layer of ['base', 'outer'] as const) {
			const pants = dressLayerMask(model, 'pants', layer)
			const shoes = dressLayerMask(model, 'shoes', layer)
			const all = skinFaceMask(model, layer)
			for (let i = 0; i < all.length; i++) {
				assert.ok(!(pants[i] && shoes[i]))
				assert.equal(!!(pants[i] || shoes[i]), all[i] >= 25)
			}
		}
	}
})
test('outer-only copy preserves base and transparent source erases only selected overlay', () => {
	const base = new Uint8ClampedArray(64 * 64 * 4).fill(255)
	const empty = new Uint8ClampedArray(base.length)
	const result = composeSkinPart(base, empty, 'CLASSIC', 'CLASSIC', 'head', 'outer')
	const mask = dressLayerMask('CLASSIC', 'head', 'outer')
	for (let i = 0; i < mask.length; i++) assert.equal(result[i * 4 + 3], mask[i] ? 0 : 255)
	assert.throws(() =>
		composeSkinPart(base, new Uint8ClampedArray(1), 'CLASSIC', 'CLASSIC', 'head', 'both'),
	)
})
test('every original clothing preset contains only the intended layer and category', () => {
	for (const preset of DRESS_PRESETS) {
		for (const model of ['CLASSIC', 'SLIM'] as const) {
			const result = presetPixels(preset, model)
			const mask = dressLayerMask(
				model,
				preset.category,
				preset.category === 'base' ? 'base' : 'outer',
			)
			let visible = 0
			for (let i = 0; i < mask.length; i++) {
				if (result[i * 4 + 3]) {
					assert.ok(mask[i])
					visible++
				} else if (preset.category === 'base' && mask[i]) assert.fail('base must be opaque')
			}
			assert.ok(visible > 0)
		}
	}
})

test('a wardrobe accessory overlays only its nontransparent outer pixels', () => {
	const target = new Uint8ClampedArray(64 * 64 * 4).fill(42)
	const donor = new Uint8ClampedArray(target.length)
	const mask = skinFaceMask('CLASSIC', 'outer')
	const selected = mask.findIndex(Boolean)
	donor.set([124, 13, 220, 255], selected * 4)
	const result = addSkinAccessory(target, donor, 'CLASSIC', 'CLASSIC')
	assert.deepEqual([...result.slice(selected * 4, selected * 4 + 4)], [124, 13, 220, 255])
	for (let i = 0; i < target.length; i++)
		if (i < selected * 4 || i >= selected * 4 + 4) assert.equal(result[i], target[i])
	assert.deepEqual([...target.slice(selected * 4, selected * 4 + 4)], [42, 42, 42, 42])
})
