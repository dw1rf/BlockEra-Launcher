import type { CatalogKind, SkinCatalogItem } from './skin-catalog'

const ORIGIN =
	'https://raw.githubusercontent.com/dw1rf/BlockEra-Launcher/skin-catalog-data/catalog/'
const MAX_BODY = 4_000_000
const MAX_ITEMS = 2500
const CACHE_AGE = 10 * 60 * 1000
const cache = new Map<CatalogKind, { time: number; items: SkinCatalogItem[] }>()

export interface CatalogAttribution {
	name: string
	url: string
	license: string
}

function verifiedSource(value: unknown): value is CatalogAttribution {
	if (!value || typeof value !== 'object') return false
	const source = value as CatalogAttribution
	if (source.name === 'Mint')
		return source.url === 'https://mint.gg/free-minecraft-skins' && source.license === 'CC0-1.0'
	return (
		source.name === 'PixelPelt' &&
		/^https:\/\/freeskineditor\.com\/minecraft-skins\/[a-z0-9-]+\/$/.test(source.url) &&
		source.license === 'PixelPelt original artwork; free to use, edit, share and sell'
	)
}

function validImage(value: unknown, type: 'PNG' | 'WEBP') {
	if (typeof value !== 'string' || value.length > 100_000 || value.length < 24) return false
	if (!/^[A-Za-z0-9+/]+={0,2}$/.test(value) || value.length % 4) return false
	try {
		const head = atob(value.slice(0, 32))
		if (type === 'WEBP') return head.slice(0, 4) === 'RIFF' && head.slice(8, 12) === 'WEBP'
		return (
			head.slice(0, 8) === '\x89PNG\r\n\x1a\n' &&
			head.slice(16, 24) === '\x00\x00\x00@\x00\x00\x00@'
		)
	} catch {
		return false
	}
}

export function parseOnlineCatalog(value: unknown, kind: CatalogKind): SkinCatalogItem[] {
	if (!value || typeof value !== 'object') throw new Error('Invalid wardrobe response')
	const feed = value as { schema?: number; kind?: string; items?: unknown[] }
	if (
		feed.schema !== 1 ||
		feed.kind !== kind ||
		!Array.isArray(feed.items) ||
		feed.items.length > MAX_ITEMS
	)
		throw new Error('Unsupported wardrobe feed')
	const ids = new Set<string>()
	return feed.items.map((candidate) => {
		const item = candidate as SkinCatalogItem
		if (
			!item ||
			typeof item.id !== 'string' ||
			!/^[-a-z0-9]{1,140}$/.test(item.id) ||
			ids.has(item.id) ||
			typeof item.name !== 'string' ||
			!item.name.trim() ||
			item.name.length > 120 ||
			![
				'cool',
				'boys',
				'girls',
				'cute',
				'winter',
				'fantasy',
				'jobs',
				'spooky',
				'animals',
				'funny',
			].includes(item.group) ||
			item.category !== kind ||
			!verifiedSource(item.source) ||
			!validImage(item.texture, 'PNG') ||
			!validImage(item.preview, 'WEBP')
		)
			throw new Error('Invalid wardrobe item')
		ids.add(item.id)
		return item
	})
}

/** Requests only our public, fixed data branch. No player data or third-party request. */
export async function fetchOnlineSkinCatalog(kind: CatalogKind, client: typeof fetch = fetch) {
	const cached = cache.get(kind)
	if (cached && Date.now() - cached.time < CACHE_AGE) return cached.items
	const abort = new AbortController()
	const timeout = setTimeout(() => abort.abort(), 3500)
	try {
		const response = await client(ORIGIN + kind + '.json', {
			signal: abort.signal,
			credentials: 'omit',
			redirect: 'error',
		})
		if (!response.ok || Number(response.headers.get('content-length')) > MAX_BODY || !response.body)
			throw new Error('Invalid wardrobe response')
		const reader = response.body.getReader()
		const decoder = new TextDecoder()
		let size = 0
		let body = ''
		try {
			while (true) {
				const { value, done } = await reader.read()
				if (done) break
				size += value.byteLength
				if (size > MAX_BODY) throw new Error('Wardrobe response too large')
				body += decoder.decode(value, { stream: true })
			}
			body += decoder.decode()
		} finally {
			await reader.cancel().catch(() => {})
		}
		const items = parseOnlineCatalog(JSON.parse(body), kind)
		cache.set(kind, { time: Date.now(), items })
		return items
	} catch {
		// A temporary outage must never hide the bundled wardrobe. If the
		// app already fetched this category, retain its last validated results.
		return cached?.items ?? []
	} finally {
		clearTimeout(timeout)
	}
}

export function mergeSkinCatalog(bundled: SkinCatalogItem[], online: SkinCatalogItem[]) {
	const byId = new Map(bundled.map((item) => [item.id, item]))
	for (const item of online) byId.set(item.id, item)
	const textures = new Set<string>()
	return [...byId.values()].filter((item) => {
		if (textures.has(item.texture)) return false
		textures.add(item.texture)
		return true
	})
}
