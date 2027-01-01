import { describe, expect, it, vi } from 'vitest'

import {
	canRemixMosaicary,
	getMosaicaryPng,
	listMosaicary,
	mosaicarySkin,
	MosaicaryRateLimit,
	validateMosaicaryPng,
} from './mosaicary-catalog'

function raw(id = 'A1b2c3D4e5F6') {
	return {
		id,
		name: 'Test skin',
		by: 'Creator',
		picture: `https://mosaicary.com/api/skins/${id}/render.png?v=1`,
		page: `https://mosaicary.com/models/${id}`,
		width: 64,
		height: 64,
		legacy: false,
		hd: false,
		arms: 'slim',
		found: false,
		authorUnknown: false,
		license: 'cc0',
	}
}

function pngHeader() {
	const bytes = new Uint8Array(33)
	bytes.set([137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82])
	const view = new DataView(bytes.buffer)
	view.setUint32(16, 64)
	view.setUint32(20, 64)
	return bytes
}

const query = {
	q: 'a b',
	arms: 'slim',
	category: 'boys',
	sort: 'popular',
	source: 'all',
	page: 1,
} as const

describe('Mosaicary public catalog', () => {
	it('accepts only validated 64x64 models and exact-host documented pictures/pages', () => {
		const value = mosaicarySkin(raw())!
		expect(value.variant).toBe('SLIM')
		expect(mosaicarySkin({ ...raw(), height: 32, legacy: true })).toBeNull()
		expect(
			mosaicarySkin({ ...raw(), picture: 'https://x.example/api/skins/A1b2c3D4e5F6/render.png' }),
		).toBeNull()
		expect(
			mosaicarySkin({ ...raw(), page: 'https://mosaicary.com.evil.example/models/A1b2c3D4e5F6' }),
		).toBeNull()
		expect(mosaicarySkin({ ...raw(), arms: 'unknown' })).toBeNull()
		expect(mosaicarySkin({ ...raw(), id: '../x' })).toBeNull()
	})
	it('permits a remix only for explicitly public-domain published skins', () => {
		expect(canRemixMosaicary(mosaicarySkin(raw())!)).toBe(true)
		for (const change of [
			{ license: 'arr' },
			{ license: 'cc-by' },
			{ found: true },
			{ authorUnknown: true },
			{ license: null },
		])
			expect(canRemixMosaicary(mosaicarySkin({ ...raw(), ...change })!)).toBe(false)
	})
	it('requests a bounded filtered page, deduplicates results and never sends credentials', async () => {
		const client = vi.fn(
			async () =>
				new Response(
					JSON.stringify({
						total: 122,
						page: 1,
						next: 'https://mosaicary.com/api/skins?page=2',
						skins: [raw(), raw(), { ...raw(), height: 32 }],
					}),
					{ headers: { 'content-type': 'application/json' } },
				),
		)
		const page = await listMosaicary(query, undefined, client)
		expect(page.items).toHaveLength(1)
		expect(page.hasMore).toBe(true)
		const [url, options] = client.mock.calls[0] as unknown as [URL, RequestInit]
		expect(url.origin).toBe('https://mosaicary.com')
		expect(url.searchParams.get('q')).toBe('a b')
		expect(url.searchParams.get('per')).toBe('24')
		expect(url.searchParams.get('size')).toBe('64')
		expect(url.searchParams.get('arms')).toBe('slim')
		expect(options.credentials).toBe('omit')
		expect(options.redirect).toBe('error')
	})
	it('rejects hostile pagination URLs and handles rate limits', async () => {
		await expect(
			listMosaicary(
				{ ...query, q: 'evil' },
				undefined,
				async () =>
					new Response(
						JSON.stringify({
							total: 10,
							page: 1,
							next: 'https://elsewhere.test/api/skins',
							skins: [],
						}),
						{ headers: { 'content-type': 'application/json' } },
					),
			),
		).rejects.toThrow()
		await expect(
			listMosaicary(
				{ ...query, q: 'limit' },
				undefined,
				async () => new Response('', { status: 429, headers: { 'retry-after': '90' } }),
			),
		).rejects.toBeInstanceOf(MosaicaryRateLimit)
	})
	it('validates IHDR, previews uncounted and downloads original bytes only when requested', async () => {
		const valid = pngHeader()
		validateMosaicaryPng(valid)
		expect(() => validateMosaicaryPng(valid.slice(0, 20))).toThrow()
		const wrong = new Uint8Array(valid)
		new DataView(wrong.buffer).setUint32(20, 32)
		expect(() => validateMosaicaryPng(wrong)).toThrow()
		const client = vi.fn(
			async () => new Response(valid, { headers: { 'content-type': 'image/png' } }),
		)
		const value = mosaicarySkin(raw())!
		expect(await getMosaicaryPng(value, 'preview', undefined, client)).toEqual(valid)
		expect(await getMosaicaryPng(value, 'download', undefined, client)).toEqual(valid)
		const urls = client.mock.calls.map((args) => String((args as unknown[])[0]))
		expect(urls).toEqual([
			'https://mosaicary.com/api/skins/A1b2c3D4e5F6.png?for=view',
			'https://mosaicary.com/api/skins/A1b2c3D4e5F6.png',
		])
	})
})
