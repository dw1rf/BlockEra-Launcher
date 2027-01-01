import { beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
	backupProfileWorlds: vi.fn(),
	getWorldBackupSettings: vi.fn(async () => ({
		enabled: false,
		intervalMinutes: 60,
		retentionPerWorld: 5,
	})),
	getVersion: vi.fn(),
	getProcess: vi.fn(),
	getProfile: vi.fn(),
	getProjects: vi.fn(),
	updateProject: vi.fn(),
	installDependencies: vi.fn(),
}))

vi.mock('@/helpers/backups', () => ({
	backupProfileWorlds: mocks.backupProfileWorlds,
	getWorldBackupSettings: mocks.getWorldBackupSettings,
}))
vi.mock('@/helpers/cache', () => ({ get_version: mocks.getVersion }))
vi.mock('@/helpers/process', () => ({ get_by_profile_path: mocks.getProcess }))
vi.mock('@/helpers/profile', () => ({
	get: mocks.getProfile,
	get_projects: mocks.getProjects,
	update_project: mocks.updateProject,
}))
vi.mock('@/store/install', () => ({ installVersionDependencies: mocks.installDependencies }))

// Vitest hoists the mocks above this import before evaluating the module.
// eslint-disable-next-line import/first
import { runInstanceUpdate } from './instance-update'

describe('runInstanceUpdate', () => {
	beforeEach(() => {
		vi.clearAllMocks()
		mocks.getWorldBackupSettings.mockResolvedValue({
			enabled: false,
			intervalMinutes: 60,
			retentionPerWorld: 5,
		})
		mocks.getProfile.mockResolvedValue({ install_stage: 'installed' })
		mocks.getProcess.mockResolvedValue([])
		mocks.getVersion.mockImplementation(async (id: string) => ({
			id,
			version_number: `version-${id}`,
		}))
	})

	it('preserves the update count when a preflight check fails', async () => {
		mocks.getProfile.mockResolvedValue({ install_stage: 'installing' })

		const report = await runInstanceUpdate('profile-a')

		expect(report.success).toBe(false)
		expect(report.remainingUpdates).toBeNull()
		expect(mocks.updateProject).not.toHaveBeenCalled()
	})

	it('reports each partial result and verifies the installed version', async () => {
		mocks.getProjects
			.mockResolvedValueOnce({
				'a.jar': { file_name: 'a.jar', update_version_id: 'a2' },
				'b.jar': { file_name: 'b.jar', update_version_id: 'b2' },
			})
			.mockResolvedValueOnce({
				'a.jar': { file_name: 'a.jar', metadata: { version_id: 'a2' } },
				'b.jar': { file_name: 'b.jar', update_version_id: 'b2' },
			})
		mocks.updateProject.mockImplementation(async (_profile: string, path: string) => {
			if (path === 'b.jar') throw new Error('network failure')
			return path
		})

		const report = await runInstanceUpdate('profile-a')

		expect(report.success).toBe(false)
		expect(report.remainingUpdates).toBe(1)
		expect(report.items).toMatchObject([
			{ path: 'a.jar', status: 'success', installedVersion: 'version-a2' },
			{ path: 'b.jar', status: 'error', error: 'network failure' },
		])
		expect(mocks.installDependencies).toHaveBeenCalledTimes(1)
	})

	it('cancels exactly one queued mod without changing the others', async () => {
		mocks.getProjects
			.mockResolvedValueOnce({
				'a.jar': { file_name: 'a.jar', update_version_id: 'a2' },
				'b.jar': { file_name: 'b.jar', update_version_id: 'b2' },
			})
			.mockResolvedValueOnce({
				'a.jar': { file_name: 'a.jar', update_version_id: 'a2' },
				'b.jar': { file_name: 'b.jar', metadata: { version_id: 'b2' } },
			})
		mocks.updateProject.mockResolvedValue('b.jar')
		const onStart = vi.fn()
		const report = await runInstanceUpdate('profile-a', {
			shouldCancel: (path) => path === 'a.jar',
			onStart,
		})
		expect(mocks.updateProject).toHaveBeenCalledExactlyOnceWith('profile-a', 'b.jar')
		expect(onStart).toHaveBeenCalledExactlyOnceWith('b.jar')
		expect(report.items.map(({ path, status }) => ({ path, status }))).toEqual([
			{ path: 'a.jar', status: 'skipped' },
			{ path: 'b.jar', status: 'success' },
		])
		expect(report.remainingUpdates).toBe(1)
	})

	it('reports a backend cancellation as skipped without installing dependencies', async () => {
		const projects = { 'a.jar': { file_name: 'a.jar', update_version_id: 'a2' } }
		mocks.getProjects.mockResolvedValue(projects)
		mocks.updateProject.mockRejectedValue({
			field_name: 'Theseus',
			message: 'Invalid input: Загрузка отменена.',
		})
		const report = await runInstanceUpdate('profile-a')
		expect(report.items[0]).toMatchObject({ status: 'skipped', error: 'Обновление отменено.' })
		expect(mocks.installDependencies).not.toHaveBeenCalled()
		expect(report.remainingUpdates).toBe(1)
	})

	it('does no filesystem scan or backup for a fully cancelled queued batch', async () => {
		const onItem = vi.fn()
		const report = await runInstanceUpdate('profile-a', {
			onlyPaths: ['a.jar', 'b.jar'],
			shouldCancel: () => true,
			onItem,
		})
		expect(report.items.map((item) => item.status)).toEqual(['skipped', 'skipped'])
		expect(mocks.getProfile).not.toHaveBeenCalled()
		expect(mocks.getProjects).not.toHaveBeenCalled()
		expect(mocks.backupProfileWorlds).not.toHaveBeenCalled()
		expect(onItem).toHaveBeenCalledTimes(2)
	})

	it('skips repeated verification for a cancelled download and skips dependency installation', async () => {
		mocks.getProjects.mockResolvedValue({
			'a.jar': { file_name: 'a.jar', update_version_id: 'a2' },
		})
		mocks.updateProject.mockRejectedValue(new Error('Загрузка отменена.'))
		const onVerifiedProjects = vi.fn()
		const report = await runInstanceUpdate('profile-a', {
			onlyPaths: ['a.jar'],
			onVerifiedProjects,
		})
		expect(report.items[0].status).toBe('skipped')
		expect(mocks.getProjects).toHaveBeenCalledTimes(1)
		expect(mocks.installDependencies).not.toHaveBeenCalled()
		expect(onVerifiedProjects).not.toHaveBeenCalled()
	})

	it('provides the verified snapshot without asking the UI to rescan', async () => {
		const after = { 'a.jar': { file_name: 'a.jar', metadata: { version_id: 'a2' } } }
		mocks.getProjects
			.mockResolvedValueOnce({ 'a.jar': { file_name: 'a.jar', update_version_id: 'a2' } })
			.mockResolvedValueOnce(after)
		mocks.updateProject.mockResolvedValue('a.jar')
		const onVerifiedProjects = vi.fn()
		const report = await runInstanceUpdate('profile-a', { onVerifiedProjects })
		expect(report.success).toBe(true)
		expect(onVerifiedProjects).toHaveBeenCalledExactlyOnceWith(after)
		expect(mocks.getProjects).toHaveBeenCalledTimes(2)
		expect(mocks.getVersion).toHaveBeenCalledTimes(1)
	})

	it('retries only requested failed paths', async () => {
		mocks.getProjects
			.mockResolvedValueOnce({
				'a.jar': { file_name: 'a.jar', update_version_id: 'a2' },
				'b.jar': { file_name: 'b.jar', update_version_id: 'b2' },
			})
			.mockResolvedValueOnce({
				'a.jar': { file_name: 'a.jar', update_version_id: 'a2' },
				'b.jar': { file_name: 'b.jar', metadata: { version_id: 'b2' } },
			})
		mocks.updateProject.mockResolvedValue('b.jar')

		const report = await runInstanceUpdate('profile-a', { onlyPaths: ['b.jar'] })

		expect(mocks.updateProject).toHaveBeenCalledOnce()
		expect(mocks.updateProject).toHaveBeenCalledWith('profile-a', 'b.jar')
		expect(report.items).toHaveLength(1)
		expect(report.items[0]).toMatchObject({ path: 'b.jar', status: 'success' })
	})
})
