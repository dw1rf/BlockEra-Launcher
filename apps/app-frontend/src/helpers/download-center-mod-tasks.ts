import type { DownloadTask } from '@/helpers/download-progress'
import type { ModUpdateTask } from '@/helpers/mod-update-progress'

// A bar UUID belongs to a single native operation. Remember the IDs we have
// represented via the project registry so delayed native snapshots cannot
// resurrect a completed/cancelled update as a second row.
const retiredModBars = new Set<string>()

export const modUpdateTaskKey = (task: ModUpdateTask) =>
	JSON.stringify([task.profilePath, task.projectPath])

export const isVisibleModUpdate = (task: ModUpdateTask) =>
	!(task.phase === 'finished' && task.cancellationRequested)

export function modUpdateTaskProgress(task: ModUpdateTask): number | null {
	if (task.phase !== 'download' || task.fraction === null || !Number.isFinite(task.fraction))
		return null
	return Math.max(0, Math.min(100, Math.floor(task.fraction * 100)))
}

/** Only project_update bars from the same exact profile+project are duplicates. */
export function isModUpdateNativeBar(bar: DownloadTask, task: ModUpdateTask): boolean {
	return (
		bar.bar_type.type === 'project_update' &&
		(bar.loading_bar_uuid === task.barId ||
			(bar.bar_type.profile_path === task.profilePath &&
				bar.bar_type.project_path === task.projectPath))
	)
}

/** Keep recent UUIDs after completion to reject late snapshots; UUIDs are unique. */
export function reconcileNativeModBars(
	native: DownloadTask[],
	modTasks: ModUpdateTask[],
	previous: Set<string> = retiredModBars,
): DownloadTask[] {
	for (const task of modTasks) {
		if (task.barId) previous.add(task.barId)
	}
	const visible = native.filter((bar) => {
		if (bar.bar_type.type !== 'project_update') return true
		if (modTasks.some((task) => isModUpdateNativeBar(bar, task))) {
			previous.add(bar.loading_bar_uuid)
			return false
		}
		return !previous.has(bar.loading_bar_uuid) && bar.download_state !== 'cancelled'
	})
	// Bound session memory without discarding the IDs most likely to arrive late.
	while (previous.size > 4096) previous.delete(previous.values().next().value!)
	return visible
}
