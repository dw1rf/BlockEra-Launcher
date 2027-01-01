import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import ts from 'typescript'

const source = readFileSync(
	new URL('../src/helpers/download-center-mod-tasks.ts', import.meta.url),
	'utf8',
)
const { outputText } = ts.transpileModule(source, {
	compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ESNext },
})
const { reconcileNativeModBars, modUpdateTaskProgress, isVisibleModUpdate, modUpdateTaskKey } =
	await import(`data:text/javascript;base64,${Buffer.from(outputText).toString('base64')}`)
const task = (phase, overrides = {}) => ({
	profilePath: 'profile-a',
	projectPath: 'mods/anti.jar',
	phase,
	fraction: null,
	cancellationRequested: false,
	cancellationSent: false,
	...overrides,
})
const bar = (id, profile = 'profile-a', project = 'mods/anti.jar', type = 'project_update') => ({
	loading_bar_uuid: id,
	bar_type: { type, profile_path: profile, project_path: project },
	download_state: 'running',
	current: 0,
	total: 1,
	message: 'loading',
})

test('project registry supplies queued, starting, verifying and commit without pretending a percent', () => {
	for (const phase of ['queued', 'starting', 'commit', 'finished']) {
		assert.equal(isVisibleModUpdate(task(phase)), true)
		assert.equal(modUpdateTaskProgress(task(phase, { fraction: 0.5 })), null)
	}
	assert.equal(modUpdateTaskProgress(task('download', { fraction: 0.456 })), 45)
	assert.equal(modUpdateTaskProgress(task('download', { fraction: 0 })), 0)
	assert.equal(modUpdateTaskProgress(task('download', { fraction: null })), null)
	assert.equal(modUpdateTaskProgress(task('download', { fraction: NaN })), null)
	assert.equal(modUpdateTaskProgress(task('download', { fraction: 2 })), 100)
	assert.equal(isVisibleModUpdate(task('finished', { cancellationRequested: true })), false)
})

test('matching native bar is suppressed from the moment preflight starts; other profile/project/type stays visible', () => {
	const previous = new Set()
	const native = [
		bar('same'),
		bar('other-profile', 'profile-b'),
		bar('other-project', 'profile-a', 'mods/b.jar'),
		bar('download', 'profile-a', 'mods/anti.jar', 'project_download'),
	]
	assert.deepEqual(
		reconcileNativeModBars(native, [task('starting')], previous).map((x) => x.loading_bar_uuid),
		['other-profile', 'other-project', 'download'],
	)
	assert.notEqual(
		modUpdateTaskKey(task('starting')),
		modUpdateTaskKey(task('starting', { profilePath: 'profile-b' })),
	)
})

test('explicit bar UUID handles missing native paths and delayed snapshots cannot resurrect completed or cancelled tasks', () => {
	const previous = new Set()
	const native = [bar('tracked', undefined, ''), bar('other', 'profile-b')]
	assert.deepEqual(
		reconcileNativeModBars(native, [task('download', { barId: 'tracked' })], previous).map(
			(x) => x.loading_bar_uuid,
		),
		['other'],
	)
	assert.deepEqual(reconcileNativeModBars([], [], previous), [])
	assert.deepEqual(
		reconcileNativeModBars(native, [], previous).map((x) => x.loading_bar_uuid),
		['other'],
	)
	assert.deepEqual(
		reconcileNativeModBars([{ ...bar('cancelled'), download_state: 'cancelled' }], [], new Set()),
		[],
	)
})
