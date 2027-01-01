import assert from 'node:assert/strict'
import test from 'node:test'
import { autoTonePixel, brushOffsets } from '../src/helpers/skin-tone.js'

test('auto tone varies individual pixels but remains stable within a stroke', () => {
	const color = [140, 50, 180, 255]
	const tones = Array.from({ length: 64 }, (_, x) => autoTonePixel(color, x, 12, 4, 16))
	assert.ok(new Set(tones.map((tone) => tone.join(','))).size > 8)
	assert.deepEqual(tones[12], autoTonePixel(color, 12, 12, 4, 16))
	assert.notDeepEqual(
		tones,
		Array.from({ length: 64 }, (_, x) => autoTonePixel(color, x, 12, 5, 16)),
	)
	assert.ok(tones.every((tone) => tone[3] === 255 && tone[2] >= tone[0] && tone[0] >= tone[1]))
})

test('zero strength preserves the chosen color, and extremes remain bounded and varied', () => {
	assert.deepEqual(autoTonePixel([10, 20, 30, 200], 5, 2, 1, 0), [10, 20, 30, 200])
	assert.deepEqual(autoTonePixel([10, 20, 30, 0], 5, 2, 1, 50), [10, 20, 30, 0])
	for (const rgb of [
		[0, 0, 0, 255],
		[255, 255, 255, 255],
	]) {
		const tones = Array.from({ length: 32 }, (_, x) => autoTonePixel(rgb, x, 8, 2, 16))
		assert.ok(new Set(tones.map((tone) => tone.join(','))).size > 5)
		assert.ok(tones.every((tone) => tone.every((c) => Number.isInteger(c) && c >= 0 && c <= 255)))
	}
})

test('square and circular pixel tool shapes retain the brush anchor', () => {
	assert.deepEqual(brushOffsets(1, 'round'), [{ x: 0, y: 0 }])
	assert.equal(brushOffsets(3, 'square').length, 9)
	assert.equal(brushOffsets(3, 'round').length, 5)
	assert.equal(brushOffsets(4, 'round').length, 12)
	assert.deepEqual(brushOffsets(2, 'square'), [
		{ x: -1, y: -1 },
		{ x: 0, y: -1 },
		{ x: -1, y: 0 },
		{ x: 0, y: 0 },
	])
})

test('body-space symmetry pairs limbs and reverses pixels within the correct UV face', async () => {
	const { mirroredSkinPixel } = await import('../src/helpers/skin-tone.js')
	// Two equally shaped right/left front faces in separate locations.
	const mask = new Uint8Array(64 * 64)
	for (let y = 20; y < 32; y++) {
		for (let x = 44; x < 48; x++) mask[y * 64 + x] = 16
	}
	for (let y = 52; y < 64; y++) {
		for (let x = 36; x < 40; x++) mask[y * 64 + x] = 22
	}
	assert.deepEqual(mirroredSkinPixel(mask, 44, 20), { x: 39, y: 52 })
	assert.deepEqual(mirroredSkinPixel(mask, 39, 52), { x: 44, y: 20 })
	assert.equal(mirroredSkinPixel(mask, 0, 0), null)
})
