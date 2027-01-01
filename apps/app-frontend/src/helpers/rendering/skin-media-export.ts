import { invoke } from '@tauri-apps/api/core'
import { buildSkinWebm, type EncodedSkinFrame } from './skin-webm'
import { type MediaFormat, MAX_MEDIA_BYTES, TURN_DURATION_MS, turnAngle } from './skin-media'

export interface VideoEncoding {
	mime: string
	format: 'webm' | 'mp4'
}

/** A real-time, silent, single-revolution capture. Partial recordings are never returned. */
export async function recordTurntable(
	canvas: HTMLCanvasElement,
	encoding: VideoEncoding,
	draw: (angle: number) => void,
	progress: (ratio: number) => void,
	signal: AbortSignal,
): Promise<{ blob: Blob; format: 'webm' | 'mp4' }> {
	if (signal.aborted || document.hidden) throw new DOMException('Recording cancelled', 'AbortError')
	const stream = canvas.captureStream(30)
	let recorder: MediaRecorder | undefined
	let animationFrame = 0
	let timeout = 0
	let started = 0
	let failure: unknown
	let size = 0
	const chunks: Blob[] = []
	try {
		recorder = new MediaRecorder(stream, {
			mimeType: encoding.mime,
			videoBitsPerSecond: 6_000_000,
		})
		const mediaRecorder = recorder

		const settled = new Promise<Blob>((resolve, reject) => {
			function stop() {
				cancelAnimationFrame(animationFrame)
				window.clearTimeout(timeout)
				if (mediaRecorder.state !== 'inactive') mediaRecorder.stop()
				else if (!started) reject(failure ?? new Error('Recording never started'))
			}
			function abort() {
				failure = new DOMException('Recording cancelled', 'AbortError')
				stop()
			}
			function visibility() {
				if (document.hidden) abort()
			}
			function cleanup() {
				signal.removeEventListener('abort', abort)
				document.removeEventListener('visibilitychange', visibility)
				cancelAnimationFrame(animationFrame)
				window.clearTimeout(timeout)
			}
			mediaRecorder.ondataavailable = ({ data }) => {
				if (!data.size) return
				size += data.size
				if (size > MAX_MEDIA_BYTES) {
					failure = new Error('Recording is too large')
					stop()
				} else {
					chunks.push(data)
				}
			}
			mediaRecorder.onerror = (event) => {
				failure = event
				stop()
			}
			mediaRecorder.onstop = () => {
				cleanup()
				const blob = new Blob(chunks, {
					type: mediaRecorder.mimeType || chunks[0]?.type || encoding.mime,
				})
				if (failure || !blob.size) reject(failure ?? new Error('No recorded video data'))
				else resolve(blob)
			}
			function frame(now: number) {
				try {
					const elapsed = Math.max(0, now - started)
					draw(turnAngle(elapsed))
					progress(Math.min(1, elapsed / TURN_DURATION_MS))
					if (elapsed < TURN_DURATION_MS) animationFrame = requestAnimationFrame(frame)
				} catch (error) {
					failure = error
					stop()
				}
			}
			mediaRecorder.onstart = () => {
				if (signal.aborted || document.hidden) {
					abort()
					return
				}
				started = performance.now()
				animationFrame = requestAnimationFrame(frame)
				timeout = window.setTimeout(() => {
					try {
						draw(Math.PI * 2)
						progress(1)
					} catch (error) {
						failure = error
					} finally {
						stop()
					}
				}, TURN_DURATION_MS)
			}
			signal.addEventListener('abort', abort, { once: true })
			document.addEventListener('visibilitychange', visibility)
			try {
				draw(0)
				progress(0)
				mediaRecorder.start(250)
			} catch (error) {
				cleanup()
				reject(error)
			}
		})
		const blob = await settled
		if (signal.aborted) throw new DOMException('Recording cancelled', 'AbortError')
		const format = blob.type.startsWith('video/mp4')
			? 'mp4'
			: blob.type.startsWith('video/webm')
				? 'webm'
				: undefined
		if (!format) throw new Error('Unsupported recorded video container')
		return { blob, format }
	} finally {
		cancelAnimationFrame(animationFrame)
		window.clearTimeout(timeout)
		if (recorder && recorder.state !== 'inactive') recorder.stop()
		for (const track of stream.getTracks()) track.stop()
	}
}

/** The native command itself opens the user-owned save picker; JS cannot pass a path. */
export async function saveSkinMedia(blob: Blob, format: MediaFormat): Promise<boolean> {
	if (!blob.size || blob.size > MAX_MEDIA_BYTES) throw new Error('Invalid media size')
	const mediaBlob = Array.from(new Uint8Array(await blob.arrayBuffer()))
	return invoke<boolean>('plugin:minecraft-skins|export_skin_media', { mediaBlob, format })
}

export interface EncoderChoice {
	config: VideoEncoderConfig
	codec: 'vp8' | 'vp9'
}

const VIDEO_FPS = 30

/** WebCodecs uses authored timestamps instead of CPU/GPU-dependent wall-clock recording. */
export async function detectSkinEncoder(
	width: number,
	height: number,
): Promise<EncoderChoice | undefined> {
	if (typeof VideoEncoder === 'undefined' || typeof VideoFrame === 'undefined') return undefined
	for (const [mime, codec] of [
		['vp8', 'vp8'],
		['vp09.00.41.08', 'vp9'],
	] as const) {
		const config: VideoEncoderConfig = {
			codec: mime,
			width,
			height,
			bitrate: 6_000_000,
			framerate: VIDEO_FPS,
			latencyMode: 'realtime',
		}
		try {
			const result = await VideoEncoder.isConfigSupported(config)
			if (result.supported) return { config, codec }
		} catch {
			// A browser may implement the API without supporting this codec.
		}
	}
	return undefined
}

export async function encodeTurntable(
	canvas: HTMLCanvasElement,
	choice: EncoderChoice,
	draw: (angle: number) => void,
	progress: (ratio: number) => void,
	signal: AbortSignal,
): Promise<{ blob: Blob; format: 'webm' }> {
	const frames: EncodedSkinFrame[] = []
	let failure: unknown
	let size = 0
	const encoder = new VideoEncoder({
		output(chunk) {
			size += chunk.byteLength
			if (size > MAX_MEDIA_BYTES) {
				failure = new Error('Recording is too large')
				return
			}
			const data = new Uint8Array(chunk.byteLength)
			chunk.copyTo(data)
			frames.push({ timestamp: chunk.timestamp, key: chunk.type === 'key', data })
		},
		error(error) {
			failure = error
		},
	})
	function check() {
		if (signal.aborted || document.hidden)
			throw new DOMException('Recording cancelled', 'AbortError')
		if (failure) throw failure
	}
	const count = Math.round((TURN_DURATION_MS * VIDEO_FPS) / 1000)
	try {
		encoder.configure(choice.config)
		for (let index = 0; index < count; index++) {
			check()
			const timestamp = Math.round((index * 1_000_000) / VIDEO_FPS)
			const end = Math.round(((index + 1) * 1_000_000) / VIDEO_FPS)
			draw(turnAngle(timestamp / 1000))
			const frame = new VideoFrame(canvas, { timestamp, duration: end - timestamp })
			try {
				encoder.encode(frame, { keyFrame: index % VIDEO_FPS === 0 })
			} finally {
				frame.close()
			}
			if (encoder.encodeQueueSize >= 4) await encoder.flush()
			progress((index + 1) / count)
			// Yield to allow cancellation, progress display, and encoder callbacks.
			await new Promise<void>((resolve) => window.setTimeout(resolve, 0))
		}
		await encoder.flush()
		check()
		if (frames.length !== count) throw new Error('Video encoder omitted frames')
		const blob = buildSkinWebm(
			frames,
			canvas.width,
			canvas.height,
			choice.codec,
			TURN_DURATION_MS,
			VIDEO_FPS,
		)
		if (blob.size > MAX_MEDIA_BYTES) throw new Error('Recording is too large')
		return { blob, format: 'webm' }
	} finally {
		if (encoder.state !== 'closed') encoder.close()
	}
}
