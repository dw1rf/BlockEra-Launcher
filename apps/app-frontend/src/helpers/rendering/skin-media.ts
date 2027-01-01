export const FRAME_PRESETS = [
	{ id: 'square', width: 1080, height: 1080 },
	{ id: 'portrait', width: 1080, height: 1920 },
	{ id: 'landscape', width: 1920, height: 1080 },
] as const

export const BACKGROUNDS = [
	{ id: 'violet', colors: ['#643ab0', '#27144f'] },
	{ id: 'night', colors: ['#202f55', '#0b1020'] },
	{ id: 'sunset', colors: ['#ff9b76', '#7b315e'] },
	{ id: 'ocean', colors: ['#47a9ed', '#12446f'] },
	{ id: 'mint', colors: ['#75c6ac', '#185448'] },
	{ id: 'transparent', colors: null },
] as const

export const POSES = ['stand', 'walk', 'wave', 'zombie', 'hero', 'sit'] as const
export const LIGHTING_PRESETS = ['soft', 'studio', 'dramatic'] as const
export const CAMERA_PRESETS = ['front', 'portrait', 'side', 'back'] as const
export const TURN_DURATION_MS = 4000
export const MAX_MEDIA_BYTES = 32 * 1024 * 1024

export type FramePreset = (typeof FRAME_PRESETS)[number]
export type BackgroundPreset = (typeof BACKGROUNDS)[number]['id']
export type PosePreset = (typeof POSES)[number]
export type LightingPreset = (typeof LIGHTING_PRESETS)[number]
export type CameraPreset = (typeof CAMERA_PRESETS)[number]
export type MediaFormat = 'png' | 'webm' | 'mp4'

type Rotation = [number, number, number]
export function poseRotations(pose: PosePreset): Record<string, Rotation> {
	const angles: Record<string, Rotation> = {
		Head: [0, 0, 0],
		Body: [0, 0, 0],
		Right_Arm: [0, 0, 0.045],
		Left_Arm: [0, 0, -0.045],
		Right_Leg: [0, 0, 0],
		Left_Leg: [0, 0, 0],
	}
	switch (pose) {
		case 'walk':
			angles.Right_Arm = [0.55, 0, 0.08]
			angles.Left_Arm = [-0.55, 0, -0.08]
			angles.Right_Leg = [-0.58, 0, 0]
			angles.Left_Leg = [0.58, 0, 0]
			break
		case 'wave':
			angles.Right_Arm = [0.12, 0, 2.45]
			angles.Head = [0, 0, -0.1]
			break
		case 'zombie':
			angles.Right_Arm = [1.45, 0, 0.05]
			angles.Left_Arm = [1.45, 0, -0.05]
			angles.Right_Leg = [-0.18, 0, 0]
			angles.Left_Leg = [0.18, 0, 0]
			break
		case 'hero':
			angles.Right_Arm = [0.15, 0, 0.42]
			angles.Left_Arm = [-0.12, 0, -0.42]
			angles.Right_Leg = [0, 0, 0.13]
			angles.Left_Leg = [0, 0, -0.13]
			angles.Head = [-0.08, 0.18, 0]
			break
		case 'sit':
			angles.Right_Leg = [Math.PI / 2, 0, 0.06]
			angles.Left_Leg = [Math.PI / 2, 0, -0.06]
			angles.Right_Arm = [0.2, 0, 0.16]
			angles.Left_Arm = [0.2, 0, -0.16]
			break
	}
	return angles
}

/** Start at the current view and complete exactly one revolution. */
export function turnAngle(elapsedMs: number): number {
	return Math.min(1, Math.max(0, elapsedMs / TURN_DURATION_MS)) * Math.PI * 2
}

export function previewSize(frame: FramePreset, maxEdge = 900) {
	const scale = Math.min(1, maxEdge / Math.max(frame.width, frame.height))
	return { width: Math.round(frame.width * scale), height: Math.round(frame.height * scale) }
}

/** Prefer WebM when available; Apple WebViews can expose MP4 rather than WebM. */
export function recordingFormat(supports?: (mime: string) => boolean) {
	if (!supports) return undefined
	for (const [mime, format] of [
		['video/webm;codecs=vp9', 'webm'],
		['video/webm;codecs=vp8', 'webm'],
		['video/webm', 'webm'],
		['video/mp4;codecs=avc1.42E01E', 'mp4'],
		['video/mp4', 'mp4'],
	] as const) {
		if (supports(mime)) return { mime, format }
	}
	return undefined
}
