import { reactive } from 'vue'

import { loading_listener } from '@/helpers/events'
import { download_control, progress_bars_list } from '@/helpers/state'

export type ModUpdateTask = {
	profilePath: string
	projectPath: string
	projectName?: string
	profileName?: string
	phase: 'queued' | 'starting' | 'download' | 'commit' | 'finished'
	fraction: number | null
	barId?: string
	cancellationRequested: boolean
	cancellationSent: boolean
}

type ProjectUpdateBar = {
	loading_bar_uuid: string
	bar_type: { type: string; profile_path?: string; project_path?: string }
	download_state: 'running' | 'paused' | 'cancelled' | null
	current: number
	total: number
	message: string
}

type LoadingEvent = {
	loader_uuid: string
	fraction: number | null
	event: ProjectUpdateBar['bar_type']
	message: string
}

const tasks = reactive(new Map<string, ModUpdateTask>())
const queues = new Map<string, Promise<void>>()
const key = (profilePath: string, projectPath: string) => JSON.stringify([profilePath, projectPath])

export function getModUpdateTask(profilePath: string, projectPath: string) {
	return tasks.get(key(profilePath, projectPath))
}

export function listModUpdateTasks(): ModUpdateTask[] {
	return [...tasks.values()]
}

export function startModUpdateTask(
	profilePath: string,
	projectPath: string,
	projectName?: string,
	profileName?: string,
) {
	const taskKey = key(profilePath, projectPath)
	if (tasks.has(taskKey)) return false
	tasks.set(taskKey, {
		profilePath,
		projectPath,
		projectName,
		profileName,
		phase: 'queued',
		fraction: null,
		cancellationRequested: false,
		cancellationSent: false,
	})
	return true
}

export function removeModUpdateTask(
	profilePath: string,
	projectPath: string,
	expected?: ModUpdateTask,
) {
	const taskKey = key(profilePath, projectPath)
	if (!expected || tasks.get(taskKey) === expected) tasks.delete(taskKey)
}

export function hasModUpdateTasks(profilePath: string) {
	return [...tasks.values()].some((task) => task.profilePath === profilePath)
}

export function enqueueModUpdate(profilePath: string, operation: () => Promise<void>) {
	const previous = queues.get(profilePath) ?? Promise.resolve()
	const current = previous.catch(() => undefined).then(operation)
	queues.set(profilePath, current)
	return current.finally(() => {
		if (queues.get(profilePath) === current) queues.delete(profilePath)
	})
}

export function canCancelModUpdate(task?: ModUpdateTask) {
	return (
		!!task &&
		!task.cancellationRequested &&
		(task.phase === 'queued' || task.phase === 'starting' || task.phase === 'download')
	)
}

export async function cancelModUpdate(task: ModUpdateTask) {
	if (!canCancelModUpdate(task)) return
	task.cancellationRequested = true
	if (task.phase === 'queued') {
		// No native write has started. Release the row immediately; the batch
		// keeps this task's identity so a subsequent retry is not cancelled.
		removeModUpdateTask(task.profilePath, task.projectPath, task)
		return
	}
	if (task.phase === 'download' && task.barId) {
		await sendCancellation(task)
	}
}

async function sendCancellation(task: ModUpdateTask) {
	if (!task.barId || task.cancellationSent || task.phase !== 'download') return
	task.cancellationSent = true
	try {
		await download_control(task.barId, 'cancelled')
	} catch {
		// The operation may have just entered its noninterruptible write phase.
		// Don't report a successful cancellation or cancel another bar instead.
		task.cancellationSent = false
		task.cancellationRequested = false
	}
}

/** Real progress events carry the original project path, not just its profile. */
export function applyModUpdateProgress(event: LoadingEvent) {
	if (event.event.type !== 'project_update') return
	const { profile_path, project_path } = event.event
	if (!profile_path || !project_path) return
	const task = getModUpdateTask(profile_path, project_path)
	if (!task || task.phase === 'queued' || task.phase === 'finished') return
	if (task.barId && task.barId !== event.loader_uuid) return
	if (event.fraction === null) {
		if (task.barId === event.loader_uuid) {
			task.phase = 'commit'
			task.fraction = null
		}
		return
	}
	task.barId = event.loader_uuid
	task.phase = event.message === 'Установка проекта' ? 'commit' : 'download'
	task.fraction =
		Number.isFinite(event.fraction) && event.fraction > 0
			? Math.max(0, Math.min(1, event.fraction))
			: null
	if (task.cancellationRequested && task.phase === 'download') void sendCancellation(task)
}

let listener: Promise<void> | undefined
export function ensureModUpdateProgressListener() {
	listener ??= (async () => {
		await loading_listener(applyModUpdateProgress)
		// A view change does not recreate queued tasks or lose their current progress.
		const bars = (await progress_bars_list().catch((error) => {
			console.error('Не удалось получить текущий прогресс обновления проектов:', error)
			return {}
		})) as Record<string, ProjectUpdateBar>
		for (const bar of Object.values(bars)) {
			if (bar.bar_type.type !== 'project_update') continue
			applyModUpdateProgress({
				loader_uuid: bar.loading_bar_uuid,
				fraction: bar.total > 0 ? bar.current / bar.total : 0,
				event: bar.bar_type,
				message: bar.message,
			})
		}
	})().catch((error) => {
		listener = undefined
		console.error('Не удалось подключить прогресс обновления проектов:', error)
	})
	return listener
}

export function modUpdateLabel(task: ModUpdateTask) {
	if (task.cancellationRequested && task.phase !== 'commit' && task.phase !== 'finished')
		return 'Отмена обновления…'
	if (task.phase === 'queued') return 'Ожидает обновления'
	if (task.phase === 'commit') return 'Установка проекта'
	if (task.phase === 'finished') return 'Проверка обновления'
	return task.fraction === null
		? 'Обновление проекта…'
		: 'Обновление: ' + Math.floor(task.fraction * 100) + '%'
}
