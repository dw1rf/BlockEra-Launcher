import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const read = (file) => readFileSync(new URL(file, import.meta.url), 'utf8')
const config = JSON.parse(read('../../app/tauri.conf.json'))
const nsis = config.bundle.windows.nsis

test('language selection precedes only the initial setup wizard and persists before advancing', () => {
	const app = read('../src/App.vue')
	const wizard = read('../src/components/ui/OnboardingModal.vue')
	assert.match(app, /firstLaunchOnboarding\.value = !onboarded/)
	assert.match(app, /function openSetupWizard\(\)\s*\{\s*firstLaunchOnboarding\.value = false/)
	assert.match(app, /:choose-language="firstLaunchOnboarding"/)
	assert.match(wizard, /v-for="locale in LOCALES"/)
	assert.match(
		wizard,
		/await saveKey\('locale', locale\)[\s\S]*i18n\.global\.locale\.value = locale[\s\S]*choosingLanguage\.value = false/,
	)
	assert.match(
		wizard,
		/catch\s*\{\s*settings\.value\.locale = previous\s*languageError\.value = true/,
	)
	assert.match(wizard, /v-if="choosingLanguage"[\s\S]*v-else class="onboarding-shell"/)
})

test('native installer brand assets use NSIS-compatible true-color BMPs and retain install mode', () => {
	assert.equal(nsis.installMode, 'currentUser')
	assert.equal(nsis.installerHooks, './nsis/hooks.nsi')
	assert.equal(config.plugins.updater.windows.installMode, 'passive')
	assert.equal(nsis.displayLanguageSelector, true)
	for (const [path, width, height] of [
		[nsis.headerImage, 150, 57],
		[nsis.sidebarImage, 164, 314],
	]) {
		const bmp = readFileSync(new URL(`../../app/${path}`, import.meta.url))
		assert.equal(bmp.toString('ascii', 0, 2), 'BM')
		assert.equal(bmp.readInt32LE(18), width)
		assert.equal(bmp.readInt32LE(22), height)
		assert.equal(bmp.readUInt16LE(28), 24)
	}
})

test('language dialog does not interrupt passive, updater or silent installs', () => {
	const source = read(`../../app/${nsis.template}`)
	assert.match(source, /GetOptions\} \$CMDLINE "\/P" \$PassiveMode/)
	assert.match(source, /GetOptions\} \$CMDLINE "\/UPDATE" \$UpdateMode/)
	assert.match(
		source,
		/\$\{If\} \$PassiveMode != 1\s*\$\{AndIf\} \$UpdateMode != 1\s*\$\{AndIfNot\} \$\{Silent\}\s*!insertmacro MUI_LANGDLL_DISPLAY\s*\$\{EndIf\}/,
	)
	assert.match(source, /!insertmacro NSIS_HOOK_PREINSTALL/)
	assert.match(source, /!insertmacro NSIS_HOOK_POSTINSTALL/)
	assert.match(source, /!insertmacro MUI_UNGETLANGUAGE/)
	assert.deepEqual(nsis.languages, [
		'English',
		'Russian',
		'German',
		'SpanishInternational',
		'Spanish',
		'French',
		'Italian',
		'Malay',
		'Polish',
		'PortugueseBR',
		'Portuguese',
		'Turkish',
		'Ukrainian',
		'SimpChinese',
		'TradChinese',
	])
	for (const [locale, file] of Object.entries(nsis.customLanguageFiles)) {
		const lines = read(`../../app/${file}`).trim().split('\n')
		assert.equal(lines.length, 27, locale)
		assert.ok(
			lines.every((line) => line.includes(`\${LANG_${locale.toUpperCase()}}`)),
			locale,
		)
	}
})

test('branded finish retains MUI lifecycle, native update behavior and accessibility', () => {
	const source = read(`../../app/${nsis.template}`)
	assert.match(source, /!define MUI_FINISHPAGE_RUN_FUNCTION RunMainBinary/)
	assert.match(source, /!define MUI_FINISHPAGE_SHOWREADME_FUNCTION CreateOrUpdateDesktopShortcut/)
	assert.match(source, /!define MUI_PAGE_CUSTOMFUNCTION_SHOW BlockEraFinishShow/)
	assert.match(source, /!insertmacro MUI_PAGE_FINISH/)
	assert.match(source, /\$\{If\} \$\{RebootFlag\}\s*Return/)
	assert.match(source, /\$\{If\} \$\{IsHighContrastModeActive\}\s*Return/)
	for (const name of ['Run', 'ShowReadme']) {
		assert.ok(source.includes(`\${NSD_GetState} $mui.FinishPage.${name} $1`))
		assert.ok(source.includes(`\${NSD_SetState} $mui.FinishPage.${name} $1`))
	}
	assert.match(
		source,
		/Function BlockEraFinishLink\s*Pop \$0\s*ExecShell "open" "https:\/\/blockera\.space\/"/,
	)
})
