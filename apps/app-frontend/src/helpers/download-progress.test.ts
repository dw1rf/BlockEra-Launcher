import { describe, expect, it } from 'vitest'

import {
	calculateDownloadPopoverPosition,
	combinedTaskProgress,
	downloadTaskProgress,
	taskFileName,
	visibleDownloadTasks,
	formatDownloadBytes,
	formatDownloadSpeed,
} from './download-progress'

describe('download progress formatting', () => {
	it('formats transferred bytes and speed using binary units', () => {
		expect(formatDownloadBytes(0)).toBe('0 Б')
		expect(formatDownloadBytes(1536)).toBe('1.50 КБ')
		expect(formatDownloadSpeed(2 * 1024 * 1024)).toBe('2.00 МБ/с')
		expect(formatDownloadSpeed(undefined)).toBe('—')
	})

	it('keeps the popover inside the viewport', () => {
		expect(calculateDownloadPopoverPosition({ right: 790, bottom: 70 }, 800, 600)).toEqual({
			top: 80,
			left: 468,
			width: 320,
			maxHeight: 508,
		})

		expect(calculateDownloadPopoverPosition({ right: 50, bottom: 580 }, 300, 600)).toEqual({
			top: 588,
			left: 12,
			width: 276,
			maxHeight: 0,
		})

		const bottomEdge = calculateDownloadPopoverPosition({ right: 50, bottom: 580 }, 300, 600)
		expect(bottomEdge.top + bottomEdge.maxHeight).toBeLessThanOrEqual(588)
	})
})

describe('unified center task registry', () => {
	it('preserves independent tasks and avoids a duplicate native launcher update', () => {
		const base = { message: 'Downloading', current: 1, total: 4 }
		const tasks = visibleDownloadTasks({
			b: {
				...base,
				loading_bar_uuid: 'b',
				bar_type: { type: 'project_update', project_path: 'mods/b.jar' },
			},
			a: { ...base, loading_bar_uuid: 'a', bar_type: { type: 'pack_download', pack_name: 'Pack' } },
			c: { ...base, loading_bar_uuid: 'c', bar_type: { type: 'launcher_update' } },
		})
		expect(tasks.map((task) => task.loading_bar_uuid)).toEqual(['a', 'b'])
		expect(taskFileName(tasks[1].bar_type.project_path)).toBe('b.jar')
		expect(taskFileName('mods\\windows.jar')).toBe('windows.jar')
	})
	it('shows real progress and never invents a percentage when a task has no total', () => {
		expect(downloadTaskProgress({ current: 5, total: 20 })).toBe(25)
		expect(downloadTaskProgress({ current: 20, total: 5 })).toBe(100)
		expect(downloadTaskProgress({ current: 1, total: 0 })).toBeNull()
		expect(combinedTaskProgress([25, 75])).toBe(50)
		expect(combinedTaskProgress([25, null])).toBeNull()
		expect(combinedTaskProgress([])).toBeNull()
	})
})
