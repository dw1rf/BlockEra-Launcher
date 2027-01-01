import { strict as assert } from 'node:assert'
import { readFileSync, readdirSync } from 'node:fs'
import { test } from 'node:test'
const dir = new URL('../src/assets/skins/dress-catalog/', import.meta.url)
const manifest = JSON.parse(readFileSync(new URL('manifest.json', dir), 'utf8'))
const items = readdirSync(dir)
	.filter((f) => /-\d+\.json$/.test(f))
	.flatMap((f) => JSON.parse(readFileSync(new URL(f, dir), 'utf8')))
test('CC0 catalog retains provenance, 205 source skins and hundreds of unique garments', () => {
	assert.equal(manifest.license, 'CC0-1.0')
	assert.match(readFileSync(new URL('LICENSE.txt', dir), 'utf8'), /CC0 1\.0/)
	assert.equal(manifest.counts.skins, 205)
	assert.ok(items.filter((x) => x.category !== 'skins').length >= 450)
	assert.equal(new Set(items.map((x) => x.id)).size, items.length)
	for (const [category, count] of Object.entries(manifest.counts))
		assert.equal(items.filter((x) => x.category === category).length, count)
})
test('every bundled texture and orthographic preview has the documented image format and dimension', () => {
	for (const item of items) {
		const png = Buffer.from(item.texture, 'base64')
		assert.equal(png.subarray(0, 8).toString('hex'), '89504e470d0a1a0a', item.id)
		assert.equal(png.readUInt32BE(16), 64)
		assert.equal(png.readUInt32BE(20), 64)
		const webp = Buffer.from(item.preview, 'base64')
		assert.equal(webp.subarray(0, 4).toString(), 'RIFF', item.id)
		assert.equal(webp.subarray(8, 12).toString(), 'WEBP', item.id)
		assert.ok(item.name && item.group)
	}
})
