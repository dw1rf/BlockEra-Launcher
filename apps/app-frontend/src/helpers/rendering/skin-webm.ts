/** A small, bounded WebM writer for one VP8/VP9 video track. No audio or external decoder. */
export interface EncodedSkinFrame {
	/** Presentation timestamp in microseconds, as emitted by WebCodecs. */
	timestamp: number
	key: boolean
	data: Uint8Array
}

function concat(parts: Uint8Array[]): Uint8Array {
	const output = new Uint8Array(parts.reduce((sum, part) => sum + part.byteLength, 0))
	let offset = 0
	for (const part of parts) {
		output.set(part, offset)
		offset += part.byteLength
	}
	return output
}

function bytes(value: number, minBytes = 1): Uint8Array {
	if (!Number.isSafeInteger(value) || value < 0) throw new RangeError('Invalid EBML integer')
	const result: number[] = []
	do {
		result.unshift(value % 256)
		value = Math.floor(value / 256)
	} while (value)
	while (result.length < minBytes) result.unshift(0)
	return Uint8Array.from(result)
}

function size(value: number): Uint8Array {
	for (let length = 1; length <= 7; length++) {
		// All-ones denotes an unknown size, so reserve that value.
		if (value >= 2 ** (length * 7) - 1) continue
		const result = bytes(value, length)
		result[0] |= 0x80 >> (length - 1)
		return result
	}
	throw new RangeError('EBML element too large')
}

function element(id: number, payload: Uint8Array): Uint8Array {
	return concat([bytes(id), size(payload.byteLength), payload])
}
function group(id: number, children: Uint8Array[]): Uint8Array {
	return element(id, concat(children))
}
const integer = (id: number, value: number) => element(id, bytes(value))
const string = (id: number, value: string) => element(id, new TextEncoder().encode(value))
function float(id: number, value: number) {
	const payload = new Uint8Array(8)
	new DataView(payload.buffer).setFloat64(0, value)
	return element(id, payload)
}

export function buildSkinWebm(
	frames: EncodedSkinFrame[],
	width: number,
	height: number,
	codec: 'vp8' | 'vp9',
	durationMs: number,
	fps: number,
): Blob {
	if (
		!frames.length ||
		!frames[0].key ||
		frames[0].timestamp !== 0 ||
		durationMs <= 0 ||
		durationMs > 30_000
	)
		throw new Error('Invalid video frame sequence')
	if (width < 1 || height < 1 || width > 1920 || height > 1920 || fps <= 0)
		throw new Error('Invalid video dimensions')
	const header = group(0x1a45dfa3, [
		integer(0x4286, 1),
		integer(0x42f7, 1),
		integer(0x42f2, 4),
		integer(0x42f3, 8),
		string(0x4282, 'webm'),
		integer(0x4287, 4),
		integer(0x4285, 2),
	])
	// 1 millisecond timecode units, the fixed duration includes the last frame.
	const info = group(0x1549a966, [
		integer(0x2ad7b1, 1_000_000),
		float(0x4489, durationMs),
		string(0x4d80, 'BlockEra'),
		string(0x5741, 'BlockEra'),
	])
	const tracks = group(0x1654ae6b, [
		group(0xae, [
			integer(0xd7, 1),
			integer(0x73c5, 1),
			integer(0x83, 1),
			integer(0x9c, 0),
			string(0x86, codec === 'vp8' ? 'V_VP8' : 'V_VP9'),
			integer(0x23e383, Math.round(1_000_000_000 / fps)),
			group(0xe0, [integer(0xb0, width), integer(0xba, height)]),
		]),
	])
	let previous = -1
	const blocks = frames.map((frame) => {
		const ms = Math.round(frame.timestamp / 1000)
		if (ms <= previous || ms < 0 || ms >= durationMs || !frame.data.length)
			throw new Error('Video frames are missing or out of order')
		previous = ms
		const blockHeader = Uint8Array.of(0x81, (ms >> 8) & 0xff, ms & 0xff, frame.key ? 0x80 : 0)
		return element(0xa3, concat([blockHeader, frame.data]))
	})
	const cluster = group(0x1f43b675, [integer(0xe7, 0), ...blocks])
	const segment = group(0x18538067, [info, tracks, cluster])
	return new Blob([new Uint8Array(header), new Uint8Array(segment)], { type: 'video/webm' })
}
