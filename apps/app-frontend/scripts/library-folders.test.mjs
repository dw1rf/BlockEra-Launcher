import assert from 'node:assert/strict'
import test from 'node:test'
import {
	assignLibraryFolder,
	folderCatalog,
	folderNameError,
	matchesLibraryView,
	removeLibraryFolder,
	renameLibraryFolder,
} from '../src/helpers/library-folders.js'

const legacy = {
	a: { folder: 'Survival', favorite: true, extra: 7 },
	b: { folder: 'None', favorite: false },
	c: { folder: '', favorite: true },
	d: { folder: 'Modded' },
}
test('legacy memberships migrate and empty folders persist independent of visible profiles', () => {
	assert.deepEqual(folderCatalog(['Empty', 'Survival'], legacy), [
		'Empty',
		'Modded',
		'None',
		'Survival',
	])
	assert.deepEqual(folderCatalog(['Empty'], {}), ['Empty'])
})

test('moving an instance updates only logical membership, preserving metadata', () => {
	const next = assignLibraryFolder(legacy, 'a', 'Modded')
	assert.deepEqual(next.a, { folder: 'Modded', favorite: true, extra: 7 })
	assert.deepEqual(next.b, legacy.b)
	assert.equal(legacy.a.folder, 'Survival')
	assert.deepEqual(assignLibraryFolder(next, 'a', '').a, { folder: '', favorite: true, extra: 7 })
})

test('rename and remove operate across all metadata, without profile deletion', () => {
	assert.equal(folderNameError(' modded ', folderCatalog([], legacy)), 'duplicate')
	assert.equal(folderNameError(' ', []), 'required')
	const renamed = renameLibraryFolder(legacy, folderCatalog([], legacy), 'Survival', 'Adventure')
	assert.deepEqual(renamed.organization.a, { folder: 'Adventure', favorite: true, extra: 7 })
	assert.ok(renamed.folders.includes('Adventure'))
	assert.ok(!renamed.folders.includes('Survival'))
	assert.equal(renameLibraryFolder(legacy, folderCatalog([], legacy), 'Survival', 'Modded'), null)
	const removed = removeLibraryFolder(renamed.organization, renamed.folders, 'Adventure')
	assert.deepEqual(removed.organization.a, { folder: '', favorite: true, extra: 7 })
	assert.deepEqual(Object.keys(removed.organization), Object.keys(legacy))
	assert.ok(!folderCatalog(removed.folders, removed.organization).includes('Adventure'))
})

test('folder navigation distinguishes custom names, favorites, unassigned and all builds', () => {
	assert.ok(matchesLibraryView(legacy.b, { type: 'folder', name: 'None' }))
	assert.ok(!matchesLibraryView(legacy.c, { type: 'folder', name: 'None' }))
	assert.ok(matchesLibraryView(legacy.c, { type: 'unassigned' }))
	assert.ok(matchesLibraryView(legacy.a, { type: 'favorites' }))
	assert.ok(!matchesLibraryView(legacy.b, { type: 'favorites' }))
	assert.ok(matchesLibraryView({}, { type: 'all' }))
})
