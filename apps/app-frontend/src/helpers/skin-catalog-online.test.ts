import { describe, expect, it, vi } from 'vitest'

import {
	fetchCompleteSkinCatalog,
	fetchOnlineSkinCatalog,
	mergeSkinCatalog,
	parseOnlineCatalog,
} from './skin-catalog-online'
import type { SkinCatalogItem } from './skin-catalog'
import head from '../assets/skins/dress-catalog/head-00.json'
import top from '../assets/skins/dress-catalog/top-00.json'

const item = {
	...head[0],
	category: 'head',
	source: { name: 'Mint', url: 'https://mint.gg/free-minecraft-skins', license: 'CC0-1.0' },
} as SkinCatalogItem

describe('open wardrobe updates', () => {
	it('accepts verified PNG/WebP items and credits only allowlisted sources', () => {
		const feed = { schema: 1, kind: 'head', items: [item] }
		expect(parseOnlineCatalog(feed, 'head')).toEqual([item])
		expect(() =>
			parseOnlineCatalog(
				{
					...feed,
					items: [
						{ ...item, source: { name: 'Unknown', url: 'https://example.com', license: 'CC0' } },
					],
				},
				'head',
			),
		).toThrow()
		expect(() =>
			parseOnlineCatalog({ ...feed, items: [{ ...item, texture: 'bad' }] }, 'head'),
		).toThrow()
		expect(() => parseOnlineCatalog({ ...feed, items: [item, item] }, 'head')).toThrow()
		expect(() => parseOnlineCatalog({ ...feed, kind: 'shoes' }, 'head')).toThrow()
	})
	it('merges updates without duplicate textures or IDs', () => {
		expect(
			mergeSkinCatalog(
				[item],
				[
					{ ...item, name: 'Updated' },
					{ ...item, id: 'duplicate' },
				],
			),
		).toEqual([{ ...item, name: 'Updated' }])
	})
	it('returns an empty online list on unavailable feed and never sends credentials', async () => {
		const client = vi.fn(async () => new Response('unavailable', { status: 503 }))
		expect(await fetchOnlineSkinCatalog('shoes', client)).toEqual([])
		expect(client).toHaveBeenCalledWith(
			'https://raw.githubusercontent.com/dw1rf/BlockEra-Launcher/skin-catalog-data/catalog/shoes.json',
			expect.objectContaining({ credentials: 'omit', redirect: 'error' }),
		)
	})
	it('validates remote responses before caching and preserves the last good feed', async () => {
		const client = vi.fn(
			async () => new Response(JSON.stringify({ schema: 1, kind: 'head', items: [item] })),
		)
		expect(await fetchOnlineSkinCatalog('head', client)).toEqual([item])
		expect(await fetchOnlineSkinCatalog('head', client)).toEqual([item])
		expect(client).toHaveBeenCalledTimes(1)
	})
})

describe('complete online-only wardrobe', () => {
	it('gets the index, Mint chunks and supplementary items without bundled fallback', async () => {
		const first = { ...top[0], category: 'top' }
		const client = vi.fn(async (url: RequestInfo | URL) => {
			const address = String(url)
			let payload: unknown
			if (address.endsWith('/full-index.json'))
				payload = { schema: 2, mint: { top: ['top-00.json'] }, counts: { top: 1 } }
			else if (address.endsWith('/mint/top-00.json')) payload = [first]
			else payload = { schema: 1, kind: 'top', items: [] }
			return new Response(JSON.stringify(payload))
		})
		const loaded = await fetchCompleteSkinCatalog('top', client)
		expect(loaded).toHaveLength(1)
		expect(loaded[0].source?.name).toBe('Mint')
		expect(client).toHaveBeenCalledTimes(3)
	})
	it('fails explicitly when the online catalog is unavailable instead of using a bundled wardrobe', async () => {
		// Current full index has no shoes, so the category cannot be loaded.
		const client = vi.fn(async () => new Response('unavailable', { status: 503 }))
		await expect(fetchCompleteSkinCatalog('shoes', client)).rejects.toThrow()
	})
})
