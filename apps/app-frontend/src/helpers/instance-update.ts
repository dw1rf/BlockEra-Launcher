import { backupProfileWorlds, getWorldBackupSettings } from '@/helpers/backups'
import { get_version } from '@/helpers/cache'
import { get_by_profile_path } from '@/helpers/process'
import { get, get_projects, update_project } from '@/helpers/profile'
import type { ContentFile } from '@/helpers/types'
import { installVersionDependencies } from '@/store/install'

export type UpdateResultStatus = 'success' | 'error' | 'skipped'

export type InstanceUpdateItemResult = {
	path: string
	newPath?: string
	name: string
	targetVersionId?: string
	installedVersion?: string
	status: UpdateResultStatus
	error?: string
}

export type InstanceUpdateStep = {
	id: 'state' | 'space' | 'backup' | 'projects' | 'dependencies' | 'verify'
	label: string
	status: UpdateResultStatus
	detail?: string
}

export type InstanceUpdateReport = {
	instancePath: string
	steps: InstanceUpdateStep[]
	items: InstanceUpdateItemResult[]
	remainingUpdates: number | null
	success: boolean
}

export async function runInstanceUpdate(
	instancePath: string,
	options: {
		onItem?: (result: InstanceUpdateItemResult) => void
		/** Check each queued project independently, including bulk updates. */
		shouldCancel?: (path: string) => boolean
		onStart?: (path: string) => void
		onVerifiedProjects?: (projects: Record<string, ContentFile>) => void
		onlyPaths?: string[]
		backup?: boolean
	} = {},
): Promise<InstanceUpdateReport> {
	const steps: InstanceUpdateStep[] = []
	const items: InstanceUpdateItemResult[] = []
	const allRequestedCancelled = () =>
		!!options.onlyPaths?.length && options.onlyPaths.every((path) => options.shouldCancel?.(path))
	const cancelledReport = (): InstanceUpdateReport => {
		for (const path of options.onlyPaths ?? []) {
			const item: InstanceUpdateItemResult = {
				path,
				name: path.split(/[\\/]/).pop() ?? path,
				status: 'skipped',
				error: 'Обновление отменено.',
			}
			items.push(item)
			options.onItem?.(item)
		}
		return { instancePath, steps, items, remainingUpdates: null, success: true }
	}
	if (allRequestedCancelled()) return cancelledReport()
	const profile = await get(instancePath)
	if (allRequestedCancelled()) return cancelledReport()
	const running = await get_by_profile_path(instancePath)
	if (allRequestedCancelled()) return cancelledReport()

	if (profile.install_stage !== 'installed') {
		steps.push({
			id: 'state',
			label: 'Проверка состояния сборки',
			status: 'error',
			detail: 'Установка сборки не завершена.',
		})
		return { instancePath, steps, items, remainingUpdates: null, success: false }
	}
	if (running.length > 0) {
		steps.push({
			id: 'state',
			label: 'Проверка состояния сборки',
			status: 'error',
			detail: 'Сначала остановите Minecraft.',
		})
		return { instancePath, steps, items, remainingUpdates: null, success: false }
	}
	steps.push({ id: 'state', label: 'Проверка состояния сборки', status: 'success' })

	// В текущем IPC нет безопасного API оценки свободного места для произвольной сборки.
	steps.push({
		id: 'space',
		label: 'Проверка свободного места',
		status: 'skipped',
		detail: 'Проверка выполняется установщиком при записи файлов.',
	})

	const shouldBackup = options.backup ?? (await getWorldBackupSettings()).enabled
	if (allRequestedCancelled()) return cancelledReport()
	if (shouldBackup) {
		try {
			const backup = await backupProfileWorlds(instancePath, 'pre_update')
			if (backup.failures.length > 0)
				throw new Error(`не удалось скопировать миров: ${backup.failures.length}`)
			steps.push({
				id: 'backup',
				label: 'Точка восстановления миров',
				status: 'success',
				detail: `Создано копий: ${backup.count}`,
			})
		} catch (error) {
			steps.push({
				id: 'backup',
				label: 'Точка восстановления миров',
				status: 'error',
				detail: error instanceof Error ? error.message : String(error),
			})
			return { instancePath, steps, items, remainingUpdates: null, success: false }
		}
	} else {
		steps.push({
			id: 'backup',
			label: 'Точка восстановления миров',
			status: 'skipped',
			detail: 'Автоматические резервные копии отключены.',
		})
	}

	if (allRequestedCancelled()) return cancelledReport()
	const before = (await get_projects(instancePath, 'must_revalidate')) as Record<
		string,
		ContentFile
	>
	const candidates = Object.entries(before).filter(
		([path, file]) =>
			!!file.update_version_id &&
			(!options.onlyPaths ||
				options.onlyPaths.includes(path) ||
				options.onlyPaths.includes(file.file_name ?? '')),
	)
	if (allRequestedCancelled()) return cancelledReport()
	if (options.onlyPaths) {
		const candidatePaths = new Set(
			candidates.flatMap(([path, file]) => [path, file.file_name ?? '']),
		)
		for (const requestedPath of options.onlyPaths.filter((path) => !candidatePaths.has(path))) {
			const result: InstanceUpdateItemResult = {
				path: requestedPath,
				name: requestedPath.split(/[\\/]/).pop() ?? requestedPath,
				status: 'skipped',
				error: 'Обновление больше не доступно.',
			}
			items.push(result)
			options.onItem?.(result)
		}
	}

	if (candidates.length === 0) {
		steps.push({
			id: 'projects',
			label: 'Обновление проектов',
			status: 'skipped',
			detail: 'Доступных обновлений нет.',
		})
		steps.push({ id: 'dependencies', label: 'Обязательные зависимости', status: 'skipped' })
		steps.push({ id: 'verify', label: 'Повторная проверка', status: 'success' })
		options.onVerifiedProjects?.(before)
		return {
			instancePath,
			steps,
			items,
			remainingUpdates: Object.values(before).filter((file) => file.update_version_id).length,
			success: true,
		}
	}

	for (const [path, file] of candidates) {
		const targetVersionId = file.update_version_id
		const result: InstanceUpdateItemResult = {
			path,
			name: file.file_name ?? path.split(/[\\/]/).pop() ?? path,
			targetVersionId,
			status: 'error',
		}
		if (options.shouldCancel?.(path)) {
			result.status = 'skipped'
			result.error = 'Обновление отменено.'
			items.push(result)
			options.onItem?.(result)
			continue
		}
		try {
			options.onStart?.(path)
			result.newPath = await update_project(instancePath, path)
			if (targetVersionId) {
				const version = await get_version(targetVersionId, 'must_revalidate')
				await installVersionDependencies(profile, version)
				result.installedVersion = version.version_number
			}
			result.status = 'success'
		} catch (error) {
			result.error =
				error && typeof error === 'object' && 'message' in error
					? String(error.message)
					: String(error)
			// The backend leaves the original file alone when the cancellable
			// download fails. A committed update must never be reported cancelled.
			if (!result.newPath && result.error.includes('Загрузка отменена')) {
				result.status = 'skipped'
				result.error = 'Обновление отменено.'
			}
		}
		items.push(result)
		options.onItem?.(result)
	}

	const failed = items.filter((item) => item.status === 'error')
	const skipped = items.filter((item) => item.status === 'skipped')
	steps.push({
		id: 'projects',
		label: 'Обновление проектов',
		status: failed.length > 0 ? 'error' : 'success',
		detail: `Успешно: ${items.length - failed.length - skipped.length}, ошибок: ${failed.length}, пропущено: ${skipped.length}`,
	})
	steps.push({
		id: 'dependencies',
		label: 'Обязательные зависимости',
		status: failed.length > 0 ? 'error' : 'success',
		detail: failed.length > 0 ? 'Для неудачных обновлений зависимости не изменялись.' : undefined,
	})

	// A cancelled download did not touch the installed file. Do not scan/hash
	// the entire instance again merely to clear a cancelled spinner.
	if (items.length && items.every((item) => item.status === 'skipped' && !item.newPath)) {
		return {
			instancePath,
			steps,
			items,
			remainingUpdates: Object.values(before).filter((file) => file.update_version_id).length,
			success: true,
		}
	}

	const after = (await get_projects(instancePath, 'must_revalidate')) as Record<string, ContentFile>
	options.onVerifiedProjects?.(after)
	const remainingUpdates = Object.values(after).filter((file) => file.update_version_id).length
	let verificationFailed = false
	for (const item of items) {
		if (item.status !== 'success') continue
		const installed =
			after[item.newPath ?? item.path] ??
			Object.values(after).find((file) => file.file_name === item.name)
		if (!installed || installed.update_version_id) {
			verificationFailed = true
			item.status = 'error'
			item.error = !installed
				? 'Файл не найден после обновления.'
				: 'Backend всё ещё сообщает о доступном обновлении.'
			continue
		}
		if (
			installed.metadata?.version_id &&
			(!item.installedVersion || installed.metadata.version_id !== item.targetVersionId)
		) {
			try {
				item.installedVersion = (
					await get_version(installed.metadata.version_id, 'must_revalidate')
				).version_number
			} catch {
				item.installedVersion = installed.metadata.version_id
			}
		}
	}
	steps.push({
		id: 'verify',
		label: 'Повторная проверка',
		status: verificationFailed ? 'error' : 'success',
		detail: `Осталось обновлений: ${remainingUpdates}`,
	})

	return {
		instancePath,
		steps,
		items,
		remainingUpdates,
		success: items.every((item) => item.status !== 'error') && !verificationFailed,
	}
}
