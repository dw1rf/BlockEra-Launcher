import { check } from '@tauri-apps/plugin-updater'
import { ref, shallowRef } from 'vue'

import { areUpdatesEnabled, restartApp } from '@/helpers/utils.js'

export const allowState = ref(false)
export const installState = ref(false)
/** null indicates that the updater did not supply a content length. */
export const launcherUpdateProgress = ref(/** @type {number | null} */ (null))
export const launcherUpdateVersion = ref(/** @type {string | undefined} */ (undefined))
export const launcherUpdateDownloadedBytes = ref(0)
export const launcherUpdateInstalling = ref(false)
export const updateState = ref(false)
export const checkingState = ref(false)
export const updateError = ref('')
/** @type {import('vue').ShallowRef<import('@tauri-apps/plugin-updater').Update | null>} */
export const availableUpdate = shallowRef(null)

let activeCheck = null

export function formatUpdaterError(error) {
	if (error instanceof Error) return error.message
	if (typeof error === 'string') return error
	if (error && typeof error === 'object') {
		for (const key of ['message', 'error', 'reason']) {
			if (typeof error[key] === 'string') return error[key]
		}
		try {
			return JSON.stringify(error)
		} catch {
			return String(error)
		}
	}
	return String(error ?? 'Неизвестная ошибка')
}

export async function checkLauncherUpdate() {
	if (activeCheck) return await activeCheck
	if (installState.value && availableUpdate.value) return availableUpdate.value

	activeCheck = (async () => {
		checkingState.value = true
		updateError.value = ''
		try {
			if (!(await areUpdatesEnabled())) {
				availableUpdate.value = null
				updateState.value = false
				allowState.value = false
				return null
			}

			const update = await check()
			availableUpdate.value = update
			updateState.value = Boolean(update)
			allowState.value = Boolean(update)
			return update
		} catch (error) {
			availableUpdate.value = null
			updateState.value = false
			allowState.value = false
			updateError.value = formatUpdaterError(error)
			console.error('Не удалось проверить обновления BlockEra:', error)
			return null
		} finally {
			checkingState.value = false
			activeCheck = null
		}
	})()

	return await activeCheck
}

export async function installLauncherUpdate() {
	if (installState.value) return
	installState.value = true
	launcherUpdateProgress.value = null
	launcherUpdateVersion.value = undefined
	launcherUpdateDownloadedBytes.value = 0
	launcherUpdateInstalling.value = false
	updateError.value = ''
	try {
		const update = availableUpdate.value ?? (await checkLauncherUpdate())
		if (!update) throw new Error(updateError.value || 'Новая версия BlockEra Launcher не найдена')
		launcherUpdateVersion.value = update.version
		let totalBytes = 0
		// Install while the updater resource still lives. On Windows the installer exits the app.
		// Tauri's native callback measures the actual downloaded bytes; unknown size stays indeterminate.
		await update.downloadAndInstall((event) => {
			if (event.event === 'Started') {
				totalBytes = event.data.contentLength ?? 0
				launcherUpdateProgress.value = totalBytes > 0 ? 0 : null
			} else if (event.event === 'Progress') {
				launcherUpdateDownloadedBytes.value += event.data.chunkLength
				if (totalBytes > 0)
					launcherUpdateProgress.value = Math.min(
						100,
						Math.floor((100 * launcherUpdateDownloadedBytes.value) / totalBytes),
					)
			} else if (event.event === 'Finished') {
				launcherUpdateProgress.value = 100
				launcherUpdateInstalling.value = true
			}
		})
		availableUpdate.value = null
		updateState.value = false
		allowState.value = false
		await restartApp()
	} catch (error) {
		updateError.value = formatUpdaterError(error)
		throw error
	} finally {
		installState.value = false
		launcherUpdateInstalling.value = false
	}
}

export async function getRemote(isDownloadState) {
	const update = await checkLauncherUpdate()
	if (isDownloadState && update) await installLauncherUpdate()
	return Boolean(update)
}
