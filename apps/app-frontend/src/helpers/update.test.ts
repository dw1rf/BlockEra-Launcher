import { beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({ check: vi.fn(), restart: vi.fn(), enabled: vi.fn() }))
vi.mock('@tauri-apps/plugin-updater', () => ({ check: mocks.check }))
vi.mock('@/helpers/utils.js', () => ({
	restartApp: mocks.restart,
	areUpdatesEnabled: mocks.enabled,
}))

import {
	availableUpdate,
	checkLauncherUpdate,
	installLauncherUpdate,
	installState,
	launcherUpdateDownloadedBytes,
	launcherUpdateInstalling,
	launcherUpdateProgress,
	updateState,
} from './update.js'

beforeEach(() => {
	vi.clearAllMocks()
	availableUpdate.value = null
	updateState.value = false
	installState.value = false
	mocks.enabled.mockResolvedValue(true)
	mocks.restart.mockResolvedValue(undefined)
})

describe('launcher update progress', () => {
	it('tracks actual downloaded bytes and prevents a duplicate install', async () => {
		const download = vi.fn(async (emit) => {
			emit({ event: 'Started', data: { contentLength: 100 } })
			emit({ event: 'Progress', data: { chunkLength: 25 } })
			expect(launcherUpdateProgress.value).toBe(25)
			expect(launcherUpdateDownloadedBytes.value).toBe(25)
			await installLauncherUpdate()
			emit({ event: 'Progress', data: { chunkLength: 75 } })
			emit({ event: 'Finished' })
			expect(launcherUpdateProgress.value).toBe(100)
			expect(launcherUpdateInstalling.value).toBe(true)
		})
		mocks.check.mockResolvedValue({ version: '1.0.3', downloadAndInstall: download })
		await checkLauncherUpdate()
		await installLauncherUpdate()
		expect(download).toHaveBeenCalledTimes(1)
		expect(mocks.restart).toHaveBeenCalledTimes(1)
		expect(installState.value).toBe(false)
	})

	it('does not simulate a percentage if the native updater has no content length', async () => {
		mocks.check.mockResolvedValue({
			version: '1.0.3',
			downloadAndInstall: async (emit: (event: unknown) => void) => {
				emit({ event: 'Started', data: {} })
				emit({ event: 'Progress', data: { chunkLength: 600 } })
				expect(launcherUpdateProgress.value).toBeNull()
				expect(launcherUpdateDownloadedBytes.value).toBe(600)
				emit({ event: 'Finished' })
			},
		})
		await installLauncherUpdate()
		expect(launcherUpdateProgress.value).toBe(100)
	})
})
