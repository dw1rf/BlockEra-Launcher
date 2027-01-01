/** Stable per-pixel noise. Revisiting a pixel during one stroke does not flicker or compound. */
function pixelNoise(x, y, seed) {
	let value =
		Math.imul(x + 1, 0x9e3779b1) ^ Math.imul(y + 1, 0x85ebca77) ^ Math.imul(seed + 1, 0xc2b2ae3d)
	value = Math.imul(value ^ (value >>> 16), 0x7feb352d)
	value = Math.imul(value ^ (value >>> 15), 0x846ca68b)
	return ((value ^ (value >>> 16)) >>> 0) / 0xffffffff
}

/**
 * Vary brightness toward white or black, retaining the chosen hue and alpha.
 * Extremely dark/light colors vary away from their respective clipping boundary.
 */
export function autoTonePixel(rgba, x, y, seed, strength) {
	const amount = Math.min(1, Math.max(0, Number(strength) / 100 || 0))
	if (!amount || rgba[3] === 0) return [...rgba]
	let shade = (pixelNoise(x, y, seed) * 2 - 1) * amount * 0.8
	const channels = rgba.slice(0, 3)
	if (Math.max(...channels) < 12) shade = Math.abs(shade)
	else if (Math.min(...channels) > 243) shade = -Math.abs(shade)
	return channels
		.map((channel) =>
			Math.round(shade >= 0 ? channel + (255 - channel) * shade : channel * (1 + shade)),
		)
		.concat(rgba[3])
}

/** Square or circular pixel brush footprint, preserving the existing even-size anchor. */
export function brushOffsets(size, shape = 'square') {
	const diameter = Math.min(64, Math.max(1, Math.round(size) || 1))
	const low = 0 - Math.floor(diameter / 2)
	const center = low + (diameter - 1) / 2
	const radius = (diameter - 1) / 2 + 0.25
	const offsets = []
	for (let y = low; y < low + diameter; y++) {
		for (let x = low; x < low + diameter; x++) {
			if (shape === 'round' && Math.hypot(x - center, y - center) > radius) continue
			offsets.push({ x, y })
		}
	}
	return offsets
}

/**
 * Mirror an atlas pixel across the character's sagittal plane rather than the
 * flat PNG. Region numbering follows skinFaceMask's six faces per body part.
 * Left/right limbs and side faces swap; front/back and caps reverse their X.
 */
export function createSkinMirrorMap(mask, atlasSize = 64) {
	const bounds = new Map()
	for (let index = 0; index < mask.length; index++) {
		const region = mask[index]
		if (!region) continue
		const x = index % atlasSize
		const y = Math.floor(index / atlasSize)
		const current = bounds.get(region) ?? { left: x, right: x, top: y }
		current.left = Math.min(current.left, x)
		current.right = Math.max(current.right, x)
		current.top = Math.min(current.top, y)
		bounds.set(region, current)
	}
	const result = new Int16Array(mask.length).fill(-1)
	for (let index = 0; index < mask.length; index++) {
		const region = mask[index]
		if (!region) continue
		const part = Math.floor((region - 1) / 6)
		const face = (region - 1) % 6
		const mirroredPart = [0, 1, 3, 2, 5, 4][part]
		if (mirroredPart === undefined) continue
		const targetRegion = mirroredPart * 6 + [0, 1, 4, 3, 2, 5][face] + 1
		const current = bounds.get(region)
		const target = bounds.get(targetRegion)
		if (!current || !target) continue
		const x = index % atlasSize
		const y = Math.floor(index / atlasSize)
		const px = target.right - (x - current.left)
		const py = target.top + (y - current.top)
		if (
			px >= 0 &&
			px < atlasSize &&
			py >= 0 &&
			py < atlasSize &&
			mask[py * atlasSize + px] === targetRegion
		)
			result[index] = py * atlasSize + px
	}
	return result
}

export function mirroredSkinPixel(mask, x, y, atlasSize = 64) {
	const index = createSkinMirrorMap(mask, atlasSize)[y * atlasSize + x]
	if (index === undefined || index < 0) return null
	return { x: index % atlasSize, y: Math.floor(index / atlasSize) }
}
