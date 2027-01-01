import { Box3, Vector3 } from 'three'

import type { DressCategory } from '../skin-dress'
import type { SkinPart } from '../skin-paint'

export type SkinCameraPart = { part: SkinPart; bounds: Box3 }

const partGroups: Partial<Record<DressCategory, SkinPart[]>> = {
	head: ['head'],
	top: ['torso', 'left-arm', 'right-arm'],
	pants: ['left-leg', 'right-leg'],
	shoes: ['left-leg', 'right-leg'],
}

/** Frame the body parts that the selected wardrobe category actually modifies. */
export function skinCameraBounds(parts: SkinCameraPart[], category: DressCategory): Box3 {
	const group = partGroups[category]
	const bounds = new Box3()
	for (const { part, bounds: partBounds } of parts) {
		if (!group || group.includes(part)) bounds.union(partBounds)
	}
	if (category === 'shoes' && !bounds.isEmpty()) {
		// The shoe mask occupies the bottom four of the twelve leg texels.
		bounds.max.y = bounds.min.y + (bounds.max.y - bounds.min.y) / 3
	}
	return bounds
}

/** Fit all eight corners in a perspective view, including depth and narrow panels. */
export function skinCameraFrame(bounds: Box3, direction: Vector3, aspect: number, fov: number) {
	const target = bounds.getCenter(new Vector3())
	const back = direction.clone().normalize()
	const right = new Vector3(0, 1, 0).cross(back).normalize()
	if (right.lengthSq() < 1e-8) right.set(1, 0, 0)
	const up = back.clone().cross(right).normalize()
	const vertical = Math.tan((fov * Math.PI) / 360) * 0.78
	const horizontal = vertical * Math.max(aspect, 0.1)
	let distance = 0.45
	for (const x of [bounds.min.x, bounds.max.x]) {
		for (const y of [bounds.min.y, bounds.max.y]) {
			for (const z of [bounds.min.z, bounds.max.z]) {
				const corner = new Vector3(x, y, z).sub(target)
				distance = Math.max(
					distance,
					corner.dot(back) + Math.abs(corner.dot(right)) / horizontal,
					corner.dot(back) + Math.abs(corner.dot(up)) / vertical,
				)
			}
		}
	}
	return { target, position: target.clone().addScaledVector(back, distance) }
}
