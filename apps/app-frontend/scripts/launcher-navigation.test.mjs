import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { executeInstalledInstanceAction } from '../src/helpers/instance-launch.js'

function fakeGame(running) {
	const calls = []
	return {
		calls,
		processes: async (path) => {
			calls.push(['query', path])
			return running ? [{}] : []
		},
		run: async (path) => {
			calls.push(['launch', path])
		},
		kill: async (path) => {
			calls.push(['stop', path])
		},
	}
}

test('double click starts the clicked profile, never a previously selected profile', async () => {
	const game = fakeGame(false)
	assert.equal(await executeInstalledInstanceAction('clicked', true, game), 'launched')
	assert.deepEqual(game.calls, [
		['query', 'clicked'],
		['launch', 'clicked'],
	])
})

test('double click on an existing process does not stop or duplicate it', async () => {
	const game = fakeGame(true)
	assert.equal(await executeInstalledInstanceAction('clicked', true, game), 'already-running')
	assert.deepEqual(game.calls, [['query', 'clicked']])
})

test('primary button continues to stop the selected running game', async () => {
	const game = fakeGame(true)
	assert.equal(await executeInstalledInstanceAction('selected', false, game), 'stopped')
	assert.deepEqual(game.calls, [
		['query', 'selected'],
		['stop', 'selected'],
	])
})

test('project route owns its sidebar and child suspense rather than an absent shell target', () => {
	const project = readFileSync(new URL('../src/pages/project/Index.vue', import.meta.url), 'utf8')
	assert.doesNotMatch(project, /Teleport to="#sidebar-teleport-target"/)
	assert.match(project, /<aside class="project-details-sidebar">/)
	assert.match(project, /<RouterView v-slot="{ Component }">/)
	assert.match(project, /<Suspense v-if="Component" :key="route.path"/)
	const home = readFileSync(new URL('../src/pages/Index.vue', import.meta.url), 'utf8')
	assert.match(home, /@click="selectInstance\(instance\)"/)
	assert.match(home, /@dblclick.prevent="launchCard\(instance\)"/)
})

test('official About links point only to confirmed HTTPS destinations and open externally', () => {
	const about = readFileSync(
		new URL('../src/components/ui/settings/AboutBlockEraSettings.vue', import.meta.url),
		'utf8',
	)
	for (const url of [
		'https://blockera.space/',
		'https://discord.gg/c5xAPdHhZW',
		'https://t.me/Block_Era',
		'https://www.youtube.com/@blockera.official',
		'https://www.tiktok.com/@blockera.official',
	])
		assert.ok(about.includes(url))
	assert.match(about, /target="_blank"\s+rel="noopener noreferrer"/)
	assert.doesNotMatch(about, /url: null/)
})
