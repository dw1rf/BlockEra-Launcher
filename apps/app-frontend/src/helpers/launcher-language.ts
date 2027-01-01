import i18n from '@/i18n.config'

import messageKeys from './launcher-messages.json'

export function launcherMessage(key: string, values: Record<string, string | number> = {}): string {
	return i18n.global.t(key, values)
}

export function launcherText(message: string): string {
	const key = (messageKeys as Record<string, string>)[message]
	return key ? i18n.global.t(key) : message
}

export function downloadMessage(message: string): string {
	const translated = launcherText(message)
	if (translated !== message || i18n.global.locale.value === 'en-US') return translated
	const patterns: [RegExp, string][] = [
		[/^Extracting override (.*)$/, 'blockera.download.extract-overrides'],
		[/^Running forge processor (.*)$/, 'blockera.download.forge-processor'],
		[/^Downloading mod (.*)$/, 'blockera.download.mod'],
		[/^Downloaded mod (.*)$/, 'blockera.download.mod-complete'],
		[/^Downloading (.*)$/, 'blockera.download.downloading'],
		[/^Fetching (.*)$/, 'blockera.download.fetching'],
		[/^Extracting (.*)$/, 'blockera.download.extracting'],
	]
	for (const [pattern, key] of patterns) {
		const match = pattern.exec(message)
		if (match) return launcherMessage(key, { detail: match[1] })
	}
	return message
}

/** Translate only recognized errors; callers retain the original for diagnostics. */
export function localizedError(message: string): string {
	const translated = launcherText(message)
	if (i18n.global.locale.value === 'en-US') return translated
	if (
		/^(?:TypeError:\s*)?Cannot read properties of (?:null|undefined) \(reading ['"]hide['"]\)$/.test(
			message,
		)
	) {
		return launcherMessage('blockera.error.dialog-unavailable')
	}
	if (message === '[AR] Network error: No local injector & remote unavailable') {
		return launcherMessage('blockera.error.skin-component')
	}
	if (/^(?:I\/O\s*\(std\)(?:\s+error)?:?\s*)?Failed to fetch player profile$/.test(message)) {
		return launcherMessage('blockera.error.minecraft-profile')
	}
	for (const [pattern, key] of [
		[/^Error launching Minecraft:\s*(.*)$/, 'blockera.error.minecraft-launch'],
		[/^Minecraft authentication error:\s*(.*)$/, 'blockera.error.minecraft-auth'],
	] as const) {
		const match = pattern.exec(translated)
		if (match) return launcherMessage(key, { detail: match[1] })
	}
	if (/^User is not logged in\.?$/.test(translated))
		return launcherMessage('blockera.error.no-account')
	return translated
}
