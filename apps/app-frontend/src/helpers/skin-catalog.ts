import type { DressCategory } from './skin-dress'
import { type CatalogAttribution, fetchCompleteSkinCatalog } from './skin-catalog-online'

export type CatalogKind = DressCategory | 'skins'
export interface SkinCatalogItem {
	id: string
	name: string
	group: string
	category: CatalogKind
	texture: string
	preview: string
	source?: CatalogAttribution
}

/** The licensed wardrobe is hosted separately and refreshed without a launcher build. */
export function loadSkinCatalog(kind: CatalogKind): Promise<SkinCatalogItem[]> {
	return fetchCompleteSkinCatalog(kind)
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
