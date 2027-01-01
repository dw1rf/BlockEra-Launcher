/** Folder membership is launcher UI metadata, never a filesystem operation. */
export function folderCatalog(catalog, organization) {
	const entries = [
		...(Array.isArray(catalog) ? catalog : []),
		...Object.values(organization ?? {}).map((entry) => entry?.folder),
	]
	return [...new Set(entries.filter((name) => typeof name === 'string' && name.trim()))].sort(
		(a, b) => a.localeCompare(b),
	)
}

export function folderNameError(value, folders, currentName = null) {
	const name = value.trim()
	if (!name) return 'required'
	if (
		folders.some(
			(folder) => folder !== currentName && folder.toLocaleLowerCase() === name.toLocaleLowerCase(),
		)
	)
		return 'duplicate'
	return null
}

export function assignLibraryFolder(organization, path, folder) {
	return { ...organization, [path]: { ...organization[path], folder } }
}

export function renameLibraryFolder(organization, folders, oldName, newName) {
	const name = newName.trim()
	if (!folders.includes(oldName) || folderNameError(name, folders, oldName)) return null
	return {
		organization: Object.fromEntries(
			Object.entries(organization).map(([path, meta]) => [
				path,
				meta.folder === oldName ? { ...meta, folder: name } : meta,
			]),
		),
		folders: folders.map((folder) => (folder === oldName ? name : folder)),
	}
}

export function removeLibraryFolder(organization, folders, name) {
	return {
		organization: Object.fromEntries(
			Object.entries(organization).map(([path, meta]) => [
				path,
				meta.folder === name ? { ...meta, folder: '' } : meta,
			]),
		),
		folders: folders.filter((folder) => folder !== name),
	}
}

export function matchesLibraryView(meta, view) {
	if (view.type === 'favorites') return !!meta.favorite
	if (view.type === 'unassigned') return !meta.folder
	if (view.type === 'folder') return meta.folder === view.name
	return true
}
