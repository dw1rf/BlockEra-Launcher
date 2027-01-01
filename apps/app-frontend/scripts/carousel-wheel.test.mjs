import assert from 'node:assert/strict'
import test from 'node:test'
import { scrollCarouselWithWheel } from '../src/helpers/carousel-wheel.js'

class FakeElement {
	scrollLeft = 0
	scrollWidth = 1000
	clientWidth = 300
}
globalThis.HTMLElement = FakeElement

function wheel(carousel, overrides = {}) {
	let prevented = false
	scrollCarouselWithWheel({
		currentTarget: carousel,
		ctrlKey: false,
		shiftKey: false,
		deltaX: 0,
		deltaY: 100,
		deltaMode: 0,
		cancelable: true,
		preventDefault: () => (prevented = true),
		...overrides,
	})
	return prevented
}

test('mouse wheel scrolls the carousel both directions in pixel, line and page modes', () => {
	const carousel = new FakeElement()
	assert.equal(wheel(carousel), true)
	assert.equal(carousel.scrollLeft, 100)
	assert.equal(wheel(carousel, { deltaY: 2, deltaMode: 1 }), true)
	assert.equal(carousel.scrollLeft, 132)
	assert.equal(wheel(carousel, { deltaY: 1, deltaMode: 2 }), true)
	assert.equal(carousel.scrollLeft, 432)
	assert.equal(wheel(carousel, { deltaY: -10 }), true)
	assert.equal(carousel.scrollLeft, 422)
})

test('carousel clamps to both edges then releases vertical scrolling', () => {
	const carousel = new FakeElement()
	assert.equal(wheel(carousel, { deltaY: -50 }), false)
	carousel.scrollLeft = 690
	assert.equal(wheel(carousel), true)
	assert.equal(carousel.scrollLeft, 700)
	assert.equal(wheel(carousel), false)
	assert.equal(wheel(carousel, { deltaY: -1000 }), true)
	assert.equal(carousel.scrollLeft, 0)
	assert.equal(wheel(carousel, { deltaY: -50 }), false)
})

test('native trackpad movement, zoom, shift, and nonoverflowing rows are not intercepted', () => {
	const carousel = new FakeElement()
	assert.equal(wheel(carousel, { deltaX: 200 }), false)
	assert.equal(wheel(carousel, { ctrlKey: true }), false)
	assert.equal(wheel(carousel, { shiftKey: true }), false)
	assert.equal(wheel(carousel, { cancelable: false }), false)
	carousel.scrollWidth = carousel.clientWidth
	assert.equal(wheel(carousel), false)
	assert.equal(carousel.scrollLeft, 0)
})
