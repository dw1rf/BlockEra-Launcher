import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { IntlMessageFormat } from 'intl-messageformat'

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8')
const activeLocales = Array.from(
	read('../../../packages/ui/src/composables/i18n.ts').matchAll(/^\s*\{ code: '([^']+)'/gm),
	(match) => match[1],
)
const messages = (locale) => JSON.parse(read(`../src/locales/${locale}/index.json`))
const english = messages('en-US')

function argumentNames(ast) {
	const names = new Set()
	function visit(nodes) {
		for (const node of nodes) {
			if ((node.type >= 1 && node.type <= 6) || node.type === 8) names.add(node.value)
			if (node.options) Object.values(node.options).forEach((option) => visit(option.value))
			if (node.children) visit(node.children)
		}
	}
	visit(ast)
	return Array.from(names).sort()
}

test('every selectable launcher locale contains every source key and valid ICU arguments', () => {
	assert.ok(activeLocales.length >= 16)
	const englishArguments = Object.fromEntries(
		Object.entries(english).map(([key, { message }]) => [
			key,
			argumentNames(new IntlMessageFormat(message, 'en-US').getAst()),
		]),
	)
	for (const locale of activeLocales) {
		const dictionary = messages(locale)
		for (const [key, { message: source }] of Object.entries(english)) {
			const message = dictionary[key]?.message
			assert.equal(typeof message, 'string', `${locale}: missing ${key}`)
			assert.ok(message.trim(), `${locale}: empty ${key}`)
			assert.doesNotMatch(message, /▁|�|ZXQ\d+QXZ/i, `${locale}: tokenizer artifact ${key}`)
			assert.deepEqual(
				argumentNames(new IntlMessageFormat(message, locale).getAst()),
				englishArguments[key],
				`${locale}: argument mismatch for ${key} (${source})`,
			)
		}
	}
})

test('localized home launch timestamp and placeholders use the chosen language', () => {
	const expected = {
		'ru-RU': 'Последний запуск:',
		'en-US': 'Last launch:',
		'de-DE': 'Letzter Start:',
		'es-ES': 'Último inicio:',
		'fr-FR': 'Dernier lancement',
		'it-IT': 'Ultimo avvio:',
		'uk-UA': 'Останній запуск:',
		'zh-CN': '上次启动',
	}
	for (const locale of activeLocales) {
		const relative = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(-3, 'day')
		const localized = new IntlMessageFormat(
			messages(locale)['blockera.home.last-launch'].message,
			locale,
		).format({ time: relative })
		assert.ok(localized.includes(relative), locale)
		if (expected[locale]) assert.ok(localized.startsWith(expected[locale]), locale)
	}
	const home = read('../src/pages/Index.vue')
	assert.match(home, /useRelativeTime\(\)/)
	assert.match(home, /blockera\.home\.last-launch/)
	assert.doesNotMatch(home, /\.fromNow\(/)
	assert.match(read('../src/i18n.config.ts'), /fallbackLocale:\s*'en-US'/)
})

test('language dialog uses reviewed localized labels in all selectable languages', () => {
	const languageKey = Object.keys(english).find(
		(key) => english[key].message === 'Interface language',
	)
	assert.ok(languageKey)
	for (const locale of activeLocales) {
		if (locale === 'en-US') continue
		const label = messages(locale)[languageKey].message
		assert.notEqual(label, 'Interface language', locale)
		assert.ok(label.trim(), locale)
	}
})
