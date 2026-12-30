export const formatDownloadBytes = (bytes: unknown): string => {
	const value = Number(bytes ?? 0)
	if (!Number.isFinite(value) || value <= 0) return '0 Б'

	const units = ['Б', 'КБ', 'МБ', 'ГБ']
	const unitIndex = Math.min(Math.floor(Math.log(value) / Math.log(1024)), units.length - 1)
	const scaled = value / 1024 ** unitIndex
	const digits = unitIndex === 0 || scaled >= 100 ? 0 : scaled >= 10 ? 1 : 2
	return `${scaled.toFixed(digits)} ${units[unitIndex]}`
}

export const formatDownloadSpeed = (bytesPerSecond: unknown): string => {
	const value = Number(bytesPerSecond ?? 0)
	return Number.isFinite(value) && value > 0 ? `${formatDownloadBytes(value)}/с` : '—'
}

type AnchorRect = Pick<DOMRect, 'bottom' | 'right'>

export const calculateDownloadPopoverPosition = (
	anchor: AnchorRect,
	viewportWidth: number,
	viewportHeight: number,
	preferredWidth = 320,
	viewportMargin = 12,
	gap = 10,
) => {
	const width = Math.max(0, Math.min(preferredWidth, viewportWidth - viewportMargin * 2))
	const left = Math.min(
		Math.max(viewportMargin, anchor.right - width),
		viewportWidth - width - viewportMargin,
	)
	const viewportBottom = Math.max(viewportMargin, viewportHeight - viewportMargin)
	const top = Math.min(Math.max(viewportMargin, anchor.bottom + gap), viewportBottom)

	return {
		top,
		left,
		width,
		maxHeight: Math.max(0, viewportBottom - top),
	}
}

/** A snapshot from the native loading-bar registry. IDs are the cancellation boundary. */
export interface DownloadTask {
	loading_bar_uuid: string
	bar_type: {
		type: string
		version?: string | number
		profile_path?: string
		profile_name?: string
		project_path?: string
		pack_name?: string
	}
	message: string
	current: number
	total: number
	downloaded_bytes?: number
	bytes_per_second?: number | null
	download_state?: 'running' | 'paused' | 'cancelled' | null
}

export const downloadTaskProgress = (
	task: Pick<DownloadTask, 'current' | 'total'>,
): number | null => {
	if (!Number.isFinite(task.total) || task.total <= 0 || !Number.isFinite(task.current)) return null
	return Math.max(0, Math.min(100, Math.floor((100 * task.current) / task.total)))
}

/** Average of the individual tasks, not a byte-weighted claim (many native tasks are steps). */
export const combinedTaskProgress = (progress: Array<number | null>): number | null => {
	if (!progress.length || progress.some((value) => value === null || !Number.isFinite(value)))
		return null
	return Math.floor(
		progress.reduce<number>((sum, value) => sum + (value ?? 0), 0) / progress.length,
	)
}

export const taskFileName = (path?: string): string | undefined =>
	path?.split(/[\\/]/).filter(Boolean).at(-1)

export const visibleDownloadTasks = (
	snapshot: Record<string, DownloadTask> | undefined,
): DownloadTask[] =>
	Object.values(snapshot ?? {})
		.filter((task) => task?.loading_bar_uuid && task.bar_type?.type !== 'launcher_update')
		.sort((a, b) => a.loading_bar_uuid.localeCompare(b.loading_bar_uuid))
