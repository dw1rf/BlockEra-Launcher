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

test('accessory selection preserves all other parts and exact alpha in both arm models', () => {
	for (const targetModel of ['CLASSIC', 'SLIM'] as const) {
		for (const donorModel of ['CLASSIC', 'SLIM'] as const) {
			const target = new Uint8ClampedArray(64 * 64 * 4).fill(219)
			const donor = new Uint8ClampedArray(64 * 64 * 4)
			for (let i = 0; i < donor.length; i += 4) donor.set([17, 81, 200, 1 + ((i / 4) % 254)], i)
			const parts = ['left-leg', 'right-arm'] as const
			const selected = dressLayerMask(targetModel, 'accessories', 'outer', parts)
			const aligned = donor.slice()
			resizeSkinArms(aligned, donorModel, targetModel)
			const replaced = composeSkinPart(
				target,
				donor,
				targetModel,
				donorModel,
				'accessories',
				'outer',
				parts,
			)
			const added = addSkinAccessory(target, donor, targetModel, donorModel, parts)
			for (let i = 0; i < selected.length; i++) {
				const expected = selected[i] ? aligned : target
				assert.deepEqual(replaced.slice(i * 4, i * 4 + 4), expected.slice(i * 4, i * 4 + 4))
				assert.deepEqual(added.slice(i * 4, i * 4 + 4), expected.slice(i * 4, i * 4 + 4))
			}
			assert.deepEqual(
				composeSkinPart(target, donor, targetModel, donorModel, 'accessories', 'outer', []),
				target,
			)
			assert.deepEqual(addSkinAccessory(target, donor, targetModel, donorModel, []), target)
		}
	}
})

test('donor mannequin exposes exactly selected outer alpha while dimming only unrelated mannequin pixels', async () => {
	const { donorPartPreview } = await import('./skin-dress.ts')
	const donor = new Uint8ClampedArray(64 * 64 * 4)
	for (let i = 0; i < donor.length; i += 4) donor.set([20, 150, 220, 127], i)
	const before = donor.slice()
	const selection = dressLayerMask('SLIM', 'accessories', 'outer', ['head', 'left-leg'])
	const outer = skinFaceMask('SLIM', 'outer')
	const base = skinFaceMask('SLIM', 'base')
	const preview = donorPartPreview(donor, 'SLIM', 'accessories', 'outer', ['head', 'left-leg'])
	for (let pixel = 0; pixel < selection.length; pixel++) {
		const i = pixel * 4
		if (selection[pixel]) assert.deepEqual(preview.slice(i, i + 4), donor.slice(i, i + 4))
		else if (outer[pixel]) assert.equal(preview[i + 3], 0)
		else if (base[pixel]) {
			assert.equal(preview[i], preview[i + 1])
			assert.equal(preview[i + 1], preview[i + 2])
			assert.equal(preview[i + 3], 255)
		}
	}
	assert.deepEqual(donor, before)
})
