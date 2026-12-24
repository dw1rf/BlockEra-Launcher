import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import test from 'node:test'
import { runInNewContext } from 'node:vm'

const require = createRequire(import.meta.url)
const { parse } = require('@vue/compiler-sfc')
const { ref, computed } = require('vue')
const source = (path) => readFileSync(new URL('../src/' + path, import.meta.url), 'utf8')

test('Ely.by code modal is independent of the login modal v-if lifetime', () => {
	const { descriptor } = parse(source('components/ui/AccountsCard.vue'))
	const parents = new Map()
	function walk(node, parent) {
		const ref = node.props?.find((prop) => prop.name === 'ref')?.value?.content
		if (ref) parents.set(ref, parent)
		for (const child of node.children ?? []) {
			if (typeof child === 'object') walk(child, node)
		}
	}
	walk(descriptor.template.ast, null)
	assert.ok(parents.has('addElyByModal'))
	assert.ok(parents.has('requestElyByTwoFactorCodeModal'))
	assert.equal(parents.get('requestElyByTwoFactorCodeModal'), parents.get('addElyByModal'))
})

for (const [view, batch, busy] of [
	['Worlds', 'batchBackupPending', 'backingUp'],
	['Index', 'pendingBackupBatch', 'creatingBackup'],
]) {
	test(`${view}: individual completion does not unlock an active batch`, () => {
		const script = source(`pages/instance/${view}.vue`)
		const declaration = script.match(new RegExp(`const ${busy} = computed\\(\\(\\) => ([^\\n]+)\\)`))
		assert.ok(declaration)
		assert.match(script, /worldBackupActive\.value = event\.state === 'started'/)
		const pending = ref(true)
		const active = ref(true)
		const status = computed(() => runInNewContext(declaration[1], {
			[batch]: pending,
			worldBackupActive: active,
		}))
		assert.equal(status.value, true)
		active.value = false
		assert.equal(status.value, true)
		active.value = true
		assert.equal(status.value, true)
		active.value = false
		pending.value = false
		assert.equal(status.value, false)
	})
}

test('disabled effects reach the teleported settings dialog and its body filter', () => {
	assert.match(source('components/ui/modal/AppSettingsModal.vue'), /:class="\{ 'disable-advanced-rendering': !themeStore\.advancedRendering \}"/)
	assert.match(source('assets/stylesheets/global.scss'), /\.settings-cinematic\.disable-advanced-rendering \.modal-body \{\s*backdrop-filter: none !important;/)
})
