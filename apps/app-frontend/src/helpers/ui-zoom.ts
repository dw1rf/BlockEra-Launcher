import { getCurrentWebview } from '@tauri-apps/api/webview'

const STORAGE_KEY = 'blockera-ui-zoom'
export const UI_ZOOM_CHANGED = 'blockera-ui-zoom-changed'
export const MIN_UI_ZOOM = 80
export const MAX_UI_ZOOM = 120

export function getUiZoom(): number {
	const stored = Number(localStorage.getItem(STORAGE_KEY))
	return Number.isInteger(stored) &&
		stored >= MIN_UI_ZOOM &&
		stored <= MAX_UI_ZOOM &&
		stored % 10 === 0
		? stored
		: 100
}

export async function setUiZoom(value: number): Promise<void> {
	const zoom = Math.min(MAX_UI_ZOOM, Math.max(MIN_UI_ZOOM, Math.round(value / 10) * 10))
	const previous = getUiZoom()
	localStorage.setItem(STORAGE_KEY, String(zoom))
	window.dispatchEvent(new CustomEvent(UI_ZOOM_CHANGED, { detail: zoom }))
	try {
		await getCurrentWebview().setZoom(zoom / 100)
	} catch (error) {
		localStorage.setItem(STORAGE_KEY, String(previous))
		window.dispatchEvent(new CustomEvent(UI_ZOOM_CHANGED, { detail: previous }))
		throw error
	}
}

export function handleUiZoomShortcut(event: KeyboardEvent): void {
	if (
		!(event.metaKey || event.ctrlKey) ||
		event.altKey ||
		(event.shiftKey && event.code !== 'Equal')
	)
		return
	let next: number
	if (event.code === 'Digit0' || event.code === 'Numpad0') next = 100
	else if (event.code === 'Equal' || event.code === 'NumpadAdd') next = getUiZoom() + 10
	else if (event.code === 'Minus' || event.code === 'NumpadSubtract') next = getUiZoom() - 10
	else return
	event.preventDefault()
	void setUiZoom(next).catch((error) =>
		console.warn('Не удалось изменить масштаб интерфейса.', error),
	)
}
