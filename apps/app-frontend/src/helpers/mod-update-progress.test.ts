import { afterEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({ downloadControl: vi.fn(async () => undefined) }))
vi.mock('@/helpers/state', () => ({
	download_control: mocks.downloadControl,
	progress_bars_list: vi.fn(async () => ({})),
}))
vi.mock('@/helpers/events', () => ({ loading_listener: vi.fn(async () => () => {}) }))

import {
	applyModUpdateProgress,
	canCancelModUpdate,
	cancelModUpdate,
	enqueueModUpdate,
	getModUpdateTask,
	removeModUpdateTask,
	startModUpdateTask,
} from './mod-update-progress'

const profile = 'instance-a'
const a = 'mods/a.jar'
const b = 'mods/b.jar'
function task(path: string) {
	startModUpdateTask(profile, path)
	return getModUpdateTask(profile, path)!
}
function emit(path: string, id: string, fraction: number | null, message = 'Загрузка проекта') {
	applyModUpdateProgress({
		event: { type: 'project_update', profile_path: profile, project_path: path },
		loader_uuid: id,
		fraction,
		message,
	})
}

afterEach(() => {
	removeModUpdateTask(profile, a)
	removeModUpdateTask(profile, b)
	vi.clearAllMocks()
})

describe('per-mod update progress', () => {
	it('updates and cancels only the matching mod bar', async () => {
		const first = task(a)
		const second = task(b)
		first.phase = 'starting'
		second.phase = 'starting'
		emit(a, 'bar-a', 0.3)
		emit(b, 'bar-b', 0.8)
		expect(first.fraction).toBe(0.3)
		expect(second.fraction).toBe(0.8)
		await cancelModUpdate(first)
		expect(mocks.downloadControl).toHaveBeenCalledExactlyOnceWith('bar-a', 'cancelled')
		expect(second.cancellationRequested).toBe(false)
		expect(canCancelModUpdate(second)).toBe(true)
	})

	it('allows cancelling queued mod without an unrelated backend call', async () => {
		const first = task(a)
		const second = task(b)
		second.phase = 'starting'
		emit(b, 'bar-b', 0.5)
		await cancelModUpdate(first)
		expect(first.cancellationRequested).toBe(true)
		expect(getModUpdateTask(profile, a)).toBeUndefined()
		expect(mocks.downloadControl).not.toHaveBeenCalled()
		const retry = task(a)
		expect(retry.cancellationRequested).toBe(false)
		removeModUpdateTask(profile, a, first)
		expect(getModUpdateTask(profile, a)).toBe(retry)
	})

	it('does not interrupt file commit or confuse an old bar with the active update', async () => {
		const first = task(a)
		first.phase = 'starting'
		emit(a, 'bar-a', 0.5)
		emit(a, 'stale-bar', 0.99)
		expect(first.fraction).toBe(0.5)
		emit(a, 'bar-a', 1, 'Установка проекта')
		expect(first.phase).toBe('commit')
		expect(canCancelModUpdate(first)).toBe(false)
		await cancelModUpdate(first)
		expect(mocks.downloadControl).not.toHaveBeenCalled()
	})

	it('serializes update batches for the same profile', async () => {
		let finish!: () => void
		const order: string[] = []
		const one = enqueueModUpdate(profile, async () => {
			order.push('first')
			await new Promise<void>((resolve) => (finish = resolve))
		})
		const two = enqueueModUpdate(profile, async () => {
			order.push('second')
		})
		await vi.waitFor(() => expect(order).toEqual(['first']))
		finish()
		await Promise.all([one, two])
		expect(order).toEqual(['first', 'second'])
	})
})
