import { Box3, Vector3, PerspectiveCamera } from 'three'
import { expect, test } from 'vitest'

import { skinCameraBounds, skinCameraFrame, type SkinCameraPart } from './skin-camera'

const box = (min: [number, number, number], max: [number, number, number]) =>
	new Box3(new Vector3(...min), new Vector3(...max))
const parts: SkinCameraPart[] = [
	{ part: 'head', bounds: box([-0.25, 0.5, -0.25], [0.25, 1, 0.25]) },
	{ part: 'torso', bounds: box([-0.25, -0.25, -0.125], [0.25, 0.5, 0.125]) },
	{ part: 'left-arm', bounds: box([-0.5, -0.25, -0.125], [-0.25, 0.5, 0.125]) },
	{ part: 'right-arm', bounds: box([0.25, -0.25, -0.125], [0.5, 0.5, 0.125]) },
	{ part: 'left-leg', bounds: box([-0.25, -1, -0.125], [0, -0.25, 0.125]) },
	{ part: 'right-leg', bounds: box([0, -1, -0.125], [0.25, -0.25, 0.125]) },
]

test('category frames match the logical garment regions', () => {
	expect(skinCameraBounds(parts, 'head').min.y).toBe(0.5)
	expect(skinCameraBounds(parts, 'top').min.x).toBe(-0.5)
	expect(skinCameraBounds(parts, 'top').max.y).toBe(0.5)
	expect(skinCameraBounds(parts, 'pants').max.y).toBe(-0.25)
	expect(skinCameraBounds(parts, 'shoes').max.y).toBe(-0.75)
	expect(skinCameraBounds(parts, 'base').getSize(new Vector3()).y).toBe(2)
	expect(skinCameraBounds(parts, 'accessories')).toEqual(skinCameraBounds(parts, 'base'))
})

test('camera targets the selected region and keeps it visible in narrow and wide previews', () => {
	for (const aspect of [0.45, 0.7, 1, 1.8]) {
		for (const direction of [new Vector3(1.35, 0.5, 4.2), new Vector3(-3, 1, -1)]) {
			for (const category of ['base', 'head', 'top', 'pants', 'shoes'] as const) {
				const bounds = skinCameraBounds(parts, category)
				const { position, target } = skinCameraFrame(bounds, direction, aspect, 36)
				const camera = new PerspectiveCamera(36, aspect, 0.05, 100)
				camera.position.copy(position)
				camera.lookAt(target)
				camera.updateMatrixWorld()
				expect(target).toEqual(bounds.getCenter(new Vector3()))
				for (const x of [bounds.min.x, bounds.max.x])
					for (const y of [bounds.min.y, bounds.max.y])
						for (const z of [bounds.min.z, bounds.max.z]) {
							const projected = new Vector3(x, y, z).project(camera)
							expect(Math.abs(projected.x)).toBeLessThan(0.81)
							expect(Math.abs(projected.y)).toBeLessThan(0.81)
							expect(Math.abs(projected.z)).toBeLessThan(1)
						}
			}
		}
	}
})

test('detail views are closer than a full-body view', () => {
	const direction = new Vector3(1.35, 0.5, 4.2)
	const distance = (category: 'base' | 'head' | 'top' | 'pants' | 'shoes') => {
		const frame = skinCameraFrame(skinCameraBounds(parts, category), direction, 0.85, 36)
		return frame.position.distanceTo(frame.target)
	}
	for (const category of ['head', 'top', 'pants', 'shoes'] as const)
		expect(distance(category)).toBeLessThan(distance('base'))
	expect(distance('shoes')).toBeLessThan(distance('pants'))
})
