/**
 * Translate vertical mouse-wheel movement into horizontal carousel scrolling while
 * leaving native horizontal gestures, zoom gestures and edge scrolling alone.
 * @param {WheelEvent} event
 */
export function scrollCarouselWithWheel(event) {
	const carousel = event.currentTarget
	if (!(carousel instanceof HTMLElement) || event.ctrlKey || event.shiftKey) return
	if (event.deltaY === 0 || Math.abs(event.deltaX) >= Math.abs(event.deltaY)) return
	const maxScroll = carousel.scrollWidth - carousel.clientWidth
	if (maxScroll <= 0) return

	const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? carousel.clientWidth : 1
	const delta = event.deltaY * unit
	const current = Math.max(0, Math.min(maxScroll, carousel.scrollLeft))
	const next = Math.max(0, Math.min(maxScroll, current + delta))
	if (next === current || !event.cancelable) return

	event.preventDefault()
	carousel.scrollLeft = next
}
