import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { createRequire } from 'node:module'
const require = createRequire(import.meta.url)
const ts = require('typescript')
function loadPure(path) {
	const code = ts.transpileModule(readFileSync(new URL(path, import.meta.url), 'utf8'), {
		compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
	}).outputText
	return import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'))
}
const {
	FRAME_PRESETS,
	POSES,
	TURN_DURATION_MS,
	poseRotations,
	previewSize,
	recordingFormat,
	turnAngle,
} = await loadPure('../src/helpers/rendering/skin-media.ts')

test('all output dimensions are bounded and the preview preserves the frame aspect', () => {
	for (const preset of FRAME_PRESETS) {
		assert.ok(preset.width * preset.height <= 1920 * 1080)
		const preview = previewSize(preset)
		assert.ok(Math.max(preview.width, preview.height) <= 900)
		assert.ok(Math.abs(preview.width / preview.height - preset.width / preset.height) < 0.003)
	}
})

test('turntable rotates one revolution over 4 seconds and clamps endpoints', () => {
	assert.equal(TURN_DURATION_MS, 4000)
	assert.equal(turnAngle(-100), 0)
	assert.equal(turnAngle(2000), Math.PI)
	assert.equal(turnAngle(4000), Math.PI * 2)
	assert.equal(turnAngle(5000), Math.PI * 2)
})

test('poses reset all pivot groups and produce distinct orientations', () => {
	const expected = Object.keys(poseRotations('stand'))
	for (const pose of POSES) {
		const angles = poseRotations(pose)
		assert.deepEqual(Object.keys(angles), expected)
		assert.ok(Object.values(angles).flat().every(Number.isFinite))
	}
	assert.equal(new Set(POSES.map((pose) => JSON.stringify(poseRotations(pose)))).size, POSES.length)
})

test('media codec detection chooses a supported WebM or MP4 without fabricating a fallback', () => {
	assert.equal(
		recordingFormat(() => false),
		undefined,
	)
	assert.equal(recordingFormat(undefined), undefined)
	assert.equal(recordingFormat((type) => type.includes('vp8')).format, 'webm')
	assert.equal(recordingFormat((type) => type.startsWith('video/mp4')).format, 'mp4')
})

test('native studio export exposes no caller-supplied path and registers command', () => {
	const api = readFileSync(new URL('../../app/src/api/minecraft_skins.rs', import.meta.url), 'utf8')
	const build = readFileSync(new URL('../../app/build.rs', import.meta.url), 'utf8')
	const command = api.slice(
		api.indexOf('pub async fn export_skin_media'),
		api.indexOf('#[cfg(test)]\nmod skin_media_export_tests'),
	)
	assert.ok(!command.slice(0, command.indexOf(') -> Result')).includes('path:'))
	assert.match(command, /validate_skin_media\(format, &media_blob\)\?/)
	assert.match(command, /blocking_save_file\(\)/)
	assert.match(command, /validate_media_path\(format, &path\)\?/)
	assert.match(api, /export_skin_media,/)
	assert.match(build, /"export_skin_media"/)
})

test('WebM muxer includes a bounded 4-second duration and ordered video track', async () => {
	const { buildSkinWebm } = await loadPure('../src/helpers/rendering/skin-webm.ts')
	const frames = Array.from({ length: 120 }, (_, index) => ({
		timestamp: Math.round((index * 1_000_000) / 30),
		key: index % 30 === 0,
		data: Uint8Array.of(index, 1, 2, 3),
	}))
	const blob = buildSkinWebm(frames, 1080, 1080, 'vp8', 4000, 30)
	assert.equal(blob.type, 'video/webm')
	const data = Buffer.from(await blob.arrayBuffer())
	assert.ok(data.subarray(0, 4).equals(Buffer.from([0x1a, 0x45, 0xdf, 0xa3])))
	assert.ok(data.includes(Buffer.from([0x42, 0x82, 0x84, 0x77, 0x65, 0x62, 0x6d])))
	const duration = data.indexOf(Buffer.from([0x44, 0x89, 0x88]))
	assert.ok(duration >= 0)
	assert.equal(data.readDoubleBE(duration + 3), 4000)
	assert.throws(() => buildSkinWebm([frames[0], frames[0]], 1080, 1080, 'vp8', 4000, 30))
	assert.throws(() => buildSkinWebm([frames[1]], 1080, 1080, 'vp8', 4000, 30))
})
