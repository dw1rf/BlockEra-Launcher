import { describe, expect, it, vi } from 'vitest'

import { fetchOnlineSkinCatalog, mergeSkinCatalog, parseOnlineCatalog } from './skin-catalog-online'
import type { SkinCatalogItem } from './skin-catalog'
import head from '../assets/skins/dress-catalog/head-00.json'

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
