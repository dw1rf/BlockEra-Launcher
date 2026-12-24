import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import * as analytics from '../src/helpers/analytics.js'

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8')

test('launcher analytics hooks remain safe no-ops, including opt-in calls inherited from upstream', () => {
	const originalFetch = globalThis.fetch
	globalThis.fetch = () => { throw new Error('an analytics request was attempted') }
	try {
		analytics.initAnalytics()
		analytics.debugAnalytics()
		analytics.optInAnalytics()
		analytics.trackEvent('ProjectInstall', { project: 'fixture' })
		analytics.optOutAnalytics()
	} finally {
		globalThis.fetch = originalFetch
	}
})

test('startup loads only bundled scripts, preserving the Modrinth client and install modal', () => {
	const html = read('../index.html')
	const main = read('../src/main.js')
	const app = read('../src/App.vue')
	const security = JSON.parse(read('../../app/tauri.conf.json')).app.security
	assert.doesNotMatch(html, /<script[^>]+src=["']https?:/i)
	assert.doesNotMatch(main, /Sentry|posthog/i)
	assert.doesNotMatch(app, /tally|\/v2\/surveys/i)
	assert.equal(security.csp['script-src'], "'self'")
	assert.match(security.csp['connect-src'], /https:\/\/\*\.modrinth\.com/)
	assert.match(app, /new TauriModrinthClient/)
	assert.match(app, /new AuthFeature/)
	assert.match(app, /<ModInstallModal/)
	assert.match(app, /provideAppUpdateDownloadProgress\(appUpdateDownload\)/)
})

test('game time remains local and the UI retains historical totals', () => {
	const process = read('../../../packages/app-lib/src/state/process.rs')
	const profile = read('../../../packages/app-lib/src/api/profile/mod.rs')
	const instance = read('../src/pages/instance/Index.vue')
	assert.match(process, /prof\.recent_time_played \+= diff as u64/)
	assert.match(process, /update_playtime\(&mut last_updated_playtime, &profile_path, true\)/)
	assert.doesNotMatch(process + profile, /try_update_playtime|\/analytics\/playtime/)
	assert.match(instance, /recent_time_played.*submitted_time_played/)
})

test('recent-world history still comes from local saves and stored server join data', () => {
	const worlds = read('../../../packages/app-lib/src/api/worlds.rs')
	const recent = read('../src/components/ui/world/RecentWorldsList.vue')
	const process = read('../../../packages/app-lib/src/state/process.rs')
	assert.match(worlds, /last_played: Utc\.timestamp_millis_opt\(level_data\.last_played\)\.single\(\)/)
	assert.match(worlds, /last_played = join_log\.get\(&address\)\.copied\(\)/)
	assert.match(recent, /dayjs\(world\.last_played \?\? 0\)/)
	assert.match(recent, /instance\.last_played/)
	assert.match(process, /update_playtime\(&mut last_updated_playtime, &profile_path, false\)/)
})
