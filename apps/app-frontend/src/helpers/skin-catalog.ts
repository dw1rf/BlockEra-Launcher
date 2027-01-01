import type { DressCategory } from './skin-dress'

export type CatalogKind = DressCategory | 'skins'
export interface SkinCatalogItem {
	id: string
	name: string
	group: string
	category: CatalogKind
	texture: string
	preview: string
}

const loaders = import.meta.glob<SkinCatalogItem[]>('../assets/skins/dress-catalog/*-*.json', {
	import: 'default',
})
const cache = new Map<CatalogKind, Promise<SkinCatalogItem[]>>()

/** Load only the requested, bundled CC0 collection. No network service is required. */
export function loadSkinCatalog(kind: CatalogKind): Promise<SkinCatalogItem[]> {
	const existing = cache.get(kind)
	if (existing) return existing
	const paths = Object.keys(loaders)
		.filter((path) =>
			path
				.split('/')
				.at(-1)
				?.startsWith(kind + '-'),
		)
		.sort()
	const pending = Promise.all(paths.map((path) => loaders[path]()))
		.then((chunks) => chunks.flat().filter((item) => item.category === kind))
		.catch((error) => {
			cache.delete(kind)
			throw error
		})
	cache.set(kind, pending)
	return pending
}

export function searchSkinCatalog(items: SkinCatalogItem[], search: string, group: string) {
	const aliases: Record<string, string> = {
		худи: 'hoodie',
		толстовка: 'hoodie',
		куртка: 'jacket',
		свитер: 'sweater',
		костюм: 'suit',
		кепка: 'cap',
		шапка: 'hat',
		шлем: 'knight',
		маска: 'mask',
		платье: 'dress',
		штаны: 'pants',
		обувь: 'shoes',
		ботинки: 'shoes',
		зима: 'winter',
		зимний: 'winter',
		аниме: 'cute',
		фэнтези: 'fantasy',
	}
	const query = search.trim().toLocaleLowerCase()
	return items.filter((item) => {
		const haystack = (item.name + ' ' + item.group + ' ' + item.category).toLocaleLowerCase()
		return (
			(!group || item.group === group) &&
			(!query || query.split(/\s+/).every((part) => haystack.includes(aliases[part] ?? part)))
		)
	})
}

export const catalogTextureUrl = (item: SkinCatalogItem) => 'data:image/png;base64,' + item.texture
export const catalogPreviewUrl = (item: SkinCatalogItem) => 'data:image/webp;base64,' + item.preview
