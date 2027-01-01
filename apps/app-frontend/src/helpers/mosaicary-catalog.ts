/** Public, key-free Mosaicary API. No profile/account data is sent. */
const ORIGIN = 'https://mosaicary.com'
const PER = 24
const MAX_BYTES = 1_000_000
export const MOSAICARY_CREDIT = `${ORIGIN}/skins?from=blockera-launcher`
export const MOSAICARY_CATEGORIES = ['girls', 'boys', 'characters', 'creatures'] as const
export const MOSAICARY_SORTS = ['popular', 'new', 'downloads'] as const
export const MOSAICARY_MODELS = ['classic', 'slim'] as const

export interface MosaicaryQuery {
	q: string
	arms: '' | (typeof MOSAICARY_MODELS)[number]
	category: '' | (typeof MOSAICARY_CATEGORIES)[number]
	sort: (typeof MOSAICARY_SORTS)[number]
	source: 'all' | 'published' | 'found'
	page: number
}

export interface MosaicarySkin {
	id: string
	name: string
	by: string | null
	picture: string
	page: string
	variant: 'CLASSIC' | 'SLIM'
	license: string | null
	authorUnknown: boolean
	found: boolean
}

export interface MosaicaryPage {
	items: MosaicarySkin[]
	total: number
	hasMore: boolean
	page: number
}

const idPattern = /^[A-Za-z0-9]{12}$/
const licensePattern = /^[a-z0-9-]{1,32}$/
function record(v: unknown): v is Record<string, unknown> {
	return !!v && typeof v === 'object' && !Array.isArray(v)
}
function safeText(v: unknown, max = 180): v is string {
	return typeof v === 'string' && v.trim().length > 0 && v.length <= max
}
function fixedUrl(value: unknown, paths: string[]): string | null {
	if (typeof value !== 'string' || value.length > 512) return null
	try {
		const url = new URL(value)
		if (
			url.origin !== ORIGIN ||
			url.username ||
			url.password ||
			url.hash ||
			!paths.includes(url.pathname)
		)
			return null
		return url.href
	} catch {
		return null
	}
}

export function mosaicarySkin(value: unknown): MosaicarySkin | null {
	if (!record(value) || typeof value.id !== 'string' || !idPattern.test(value.id)) return null
	if (
		!safeText(value.name) ||
		(value.by !== null && !safeText(value.by)) ||
		value.width !== 64 ||
		value.height !== 64 ||
		value.legacy !== false ||
		value.hd !== false ||
		(value.arms !== 'classic' && value.arms !== 'slim') ||
		typeof value.found !== 'boolean' ||
		typeof value.authorUnknown !== 'boolean' ||
		(value.license !== null &&
			(typeof value.license !== 'string' || !licensePattern.test(value.license)))
	)
		return null
	const id = value.id
	const picture = fixedUrl(value.picture, [
		`/api/skins/${id}/render.png`,
		`/api/skins/${id}/front.png`,
		`/api/models/${id}/preview`,
	])
	const page = fixedUrl(value.page, [`/models/${id}`])
	if (!picture || !page) return null
	return {
		id,
		name: value.name,
		by: value.by,
		picture,
		page,
		variant: value.arms === 'slim' ? 'SLIM' : 'CLASSIC',
		license: value.license,
		authorUnknown: value.authorUnknown,
		found: value.found,
	}
}

/** An unknown/found skin must never be treated as an open-license donor. */
export function canRemixMosaicary(skin: MosaicarySkin): boolean {
	return !skin.found && !skin.authorUnknown && skin.license === 'cc0'
}

function searchUrl(query: MosaicaryQuery) {
	const url = new URL('/api/skins', ORIGIN)
	url.searchParams.set('size', '64')
	url.searchParams.set('per', String(PER))
	url.searchParams.set('page', String(Math.max(1, Math.min(100_000, Math.floor(query.page) || 1))))
	const q = query.q.trim().slice(0, 120)
	if (q) url.searchParams.set('q', q)
	if (MOSAICARY_MODELS.some((v) => v === query.arms)) url.searchParams.set('arms', query.arms)
	if (MOSAICARY_CATEGORIES.some((v) => v === query.category))
		url.searchParams.set('category', query.category)
	url.searchParams.set('sort', MOSAICARY_SORTS.includes(query.sort) ? query.sort : 'popular')
	url.searchParams.set(
		'source',
		['all', 'published', 'found'].includes(query.source) ? query.source : 'all',
	)
	return url
}

export class MosaicaryRateLimit extends Error {
	constructor(readonly retryAfter: number) {
		super('Mosaicary rate limit')
	}
}

const noCredentials: RequestInit = {
	credentials: 'omit',
	redirect: 'error',
	referrerPolicy: 'no-referrer',
}

async function boundedResponse(
	url: URL,
	max: number,
	signal?: AbortSignal,
	client: typeof fetch = fetch,
) {
	const controller = new AbortController()
	const abort = () => controller.abort()
	if (signal?.aborted) abort()
	signal?.addEventListener('abort', abort, { once: true })
	const timeout = setTimeout(abort, 10_000)
	try {
		const response = await client(url, { ...noCredentials, signal: controller.signal })
		if (response.status === 429)
			throw new MosaicaryRateLimit(Math.max(1, Number(response.headers.get('retry-after')) || 60))
		if (!response.ok || !response.body || Number(response.headers.get('content-length')) > max)
			throw new Error('Invalid Mosaicary response')
		const reader = response.body.getReader()
		const chunks: Uint8Array[] = []
		let size = 0
		try {
			while (true) {
				const { done, value } = await reader.read()
				if (done) break
				size += value.byteLength
				if (size > max) throw new Error('Mosaicary response too large')
				chunks.push(value)
			}
		} finally {
			await reader.cancel().catch(() => {})
		}
		const body = new Uint8Array(size)
		let pos = 0
		for (const chunk of chunks) {
			body.set(chunk, pos)
			pos += chunk.length
		}
		return { body, type: response.headers.get('content-type')?.split(';')[0] }
	} finally {
		clearTimeout(timeout)
		signal?.removeEventListener('abort', abort)
	}
}

const listCache = new Map<string, { page: MosaicaryPage; at: number }>()
/** Small per-query page cache; no preloading a catalog or storing raw skins. */
export async function listMosaicary(
	query: MosaicaryQuery,
	signal?: AbortSignal,
	client: typeof fetch = fetch,
): Promise<MosaicaryPage> {
	const url = searchUrl(query)
	const key = url.href
	const cached = listCache.get(key)
	if (cached && Date.now() - cached.at < 60_000) return cached.page
	const { body, type } = await boundedResponse(url, MAX_BYTES, signal, client)
	if (type !== 'application/json') throw new Error('Not a Mosaicary JSON response')
	const data: unknown = JSON.parse(new TextDecoder().decode(body))
	if (
		!record(data) ||
		!Array.isArray(data.skins) ||
		data.skins.length > PER ||
		!Number.isSafeInteger(data.total) ||
		Number(data.total) < 0 ||
		data.page !== Number(url.searchParams.get('page')) ||
		!(data.next === null || (typeof data.next === 'string' && fixedUrl(data.next, ['/api/skins'])))
	)
		throw new Error('Invalid Mosaicary catalog page')
	const ids = new Set<string>()
	const items: MosaicarySkin[] = []
	for (const raw of data.skins) {
		const item = mosaicarySkin(raw)
		if (item && !ids.has(item.id)) {
			items.push(item)
			ids.add(item.id)
		}
	}
	const page = {
		items,
		total: Number(data.total),
		hasMore: data.next !== null && Number(data.page) < 100_000,
		page: Number(data.page),
	}
	if (listCache.size >= 24) listCache.delete(listCache.keys().next().value!)
	listCache.set(key, { page, at: Date.now() })
	return page
}

export function validateMosaicaryPng(bytes: Uint8Array) {
	if (
		bytes.length < 33 ||
		bytes.length > MAX_BYTES ||
		![137, 80, 78, 71, 13, 10, 26, 10].every((v, i) => bytes[i] === v) ||
		new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength).getUint32(8) !== 13 ||
		String.fromCharCode(...bytes.slice(12, 16)) !== 'IHDR' ||
		new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength).getUint32(16) !== 64 ||
		new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength).getUint32(20) !== 64
	)
		throw new Error('Expected a 64×64 Minecraft PNG')
}

/** Selected whole preview is explicitly uncounted; applying uses the original bytes. */
export async function getMosaicaryPng(
	skin: MosaicarySkin,
	purpose: 'preview' | 'download',
	signal?: AbortSignal,
	client: typeof fetch = fetch,
) {
	if (!idPattern.test(skin.id)) throw new Error('Invalid Mosaicary identifier')
	const url = new URL(`/api/skins/${skin.id}.png`, ORIGIN)
	if (purpose === 'preview') url.searchParams.set('for', 'view')
	const { body, type } = await boundedResponse(url, MAX_BYTES, signal, client)
	if (type !== 'image/png') throw new Error('Not a skin PNG')
	validateMosaicaryPng(body)
	return body
}
