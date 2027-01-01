<script setup lang="ts">
import {
	CheckIcon,
	CoffeeIcon,
	GameIcon,
	LanguagesIcon,
	RightArrowIcon,
	UserIcon,
} from '@modrinth/assets'
import { Button, LOCALES } from '@modrinth/ui'
import { computed, nextTick, onMounted, ref } from 'vue'

import ModalWrapper from '@/components/ui/modal/ModalWrapper.vue'
import { useAppSettings } from '@/composables/use-app-settings'
import i18n from '@/i18n.config'

const props = withDefaults(defineProps<{ chooseLanguage?: boolean }>(), { chooseLanguage: false })

const emit = defineEmits<{
	accounts: []
	create: []
	java: []
	close: []
}>()

const modal = ref<InstanceType<typeof ModalWrapper>>()
const currentStep = ref(0)
const completed = ref(new Set<number>())
defineExpose({ show })
onMounted(show)
const { settings, saveKey } = await useAppSettings()
const languagePanel = ref<HTMLElement>()
const choosingLanguage = ref(props.chooseLanguage)
const languageSaving = ref(false)
const languageError = ref(false)
const selectedLocale = ref(
	LOCALES.some((locale) => locale.code === settings.value.locale) ? settings.value.locale : 'ru-RU',
)

// Translate the language page in the highlighted language before persisting it.
function languageText(key: string) {
	return i18n.global.t(key, {}, { locale: selectedLocale.value })
}

async function confirmLanguage() {
	if (languageSaving.value || !LOCALES.some((locale) => locale.code === selectedLocale.value))
		return
	const previous = settings.value.locale
	const locale = selectedLocale.value
	languageError.value = false
	languageSaving.value = true
	try {
		await saveKey('locale', locale)
		i18n.global.locale.value = locale
		document.documentElement.lang = locale
		choosingLanguage.value = false
	} catch {
		settings.value.locale = previous
		languageError.value = true
	} finally {
		languageSaving.value = false
	}
}

const steps = [
	{
		title: 'blockera.dynamic.a8235901ebe1',
		description: 'blockera.dynamic.8548a2422391',
		action: 'blockera.dynamic.987ff0ebf0a9',
		icon: UserIcon,
		event: 'accounts' as const,
	},
	{
		title: 'blockera.dynamic.a534ff745758',
		description: 'blockera.dynamic.69a1ea95a441',
		action: 'blockera.dynamic.5d142dbd0780',
		icon: GameIcon,
		event: 'create' as const,
	},
	{
		title: 'blockera.dynamic.95258fa8f681',
		description: 'blockera.dynamic.401715d221d6',
		action: 'blockera.dynamic.7da0d48bef08',
		icon: CoffeeIcon,
		event: 'java' as const,
	},
]

const progress = computed(() => Math.round((completed.value.size / steps.length) * 100))

function runStep() {
	const step = steps[currentStep.value]
	switch (step.event) {
		case 'accounts':
			emit('accounts')
			break
		case 'create':
			emit('create')
			break
		case 'java':
			emit('java')
			break
	}
	completed.value.add(currentStep.value)
	completed.value = new Set(completed.value)
	if (currentStep.value < steps.length - 1) currentStep.value += 1
}

function skipStep() {
	completed.value.add(currentStep.value)
	completed.value = new Set(completed.value)
	if (currentStep.value < steps.length - 1) currentStep.value += 1
}

async function finish() {
	await saveKey('onboarded', true)
	modal.value?.hide()
	emit('close')
}

function show() {
	choosingLanguage.value = props.chooseLanguage
	selectedLocale.value = LOCALES.some((locale) => locale.code === settings.value.locale)
		? settings.value.locale
		: 'ru-RU'
	languageError.value = false
	currentStep.value = 0
	completed.value = new Set()
	modal.value?.show()
	if (choosingLanguage.value) {
		void nextTick(() => {
			// The generic modal focuses its first input. Prefer the selected radio
			// after its own initial focus pass so keyboard users start in the saved language.
			requestAnimationFrame(() => {
				languagePanel.value
					?.querySelector<HTMLInputElement>('input:checked')
					?.focus({ preventScroll: true })
			})
		})
	}
}
</script>

<template>
	<ModalWrapper
		ref="modal"
		class="onboarding-modal"
		:header="
			choosingLanguage
				? languageText('blockera.localized.ru.1be5b7d2f7a6')
				: $t('blockera.localized.ru.1be5b7d2f7a6')
		"
		:closable="!languageSaving"
		:on-hide="() => emit('close')"
	>
		<div v-if="choosingLanguage" ref="languagePanel" class="language-shell" :lang="selectedLocale">
			<header class="language-header">
				<div class="language-mark" aria-hidden="true"><LanguagesIcon /></div>
				<div>
					<span class="language-eyebrow">BlockEra Launcher</span>
					<h2 id="setup-language-title">{{ languageText('blockera.ui.9407e9ca65ce') }}</h2>
					<p id="setup-language-description">{{ languageText('blockera.ui.ce810d5657ec') }}</p>
				</div>
			</header>
			<fieldset
				class="language-options"
				:disabled="languageSaving"
				aria-labelledby="setup-language-title"
				aria-describedby="setup-language-description"
			>
				<label
					v-for="locale in LOCALES"
					:key="locale.code"
					class="language-option"
					:class="{ selected: selectedLocale === locale.code }"
				>
					<input
						v-model="selectedLocale"
						type="radio"
						name="setup-language"
						:value="locale.code"
						:lang="locale.code"
						:autofocus="selectedLocale === locale.code"
						@change="languageError = false"
					/>
					<span :lang="locale.code">{{ locale.name }}</span>
					<CheckIcon v-if="selectedLocale === locale.code" aria-hidden="true" />
				</label>
			</fieldset>
			<footer class="language-footer">
				<p v-if="languageError" class="language-error" role="alert">
					{{ languageText('blockera.ui.8de506289d6f') }}
				</p>
				<Button color="primary" :disabled="languageSaving" @click="confirmLanguage">
					{{
						languageText(languageSaving ? 'blockera.ui.ae7e887517b0' : 'blockera.ui.2e02623966f9')
					}}
					<RightArrowIcon />
				</Button>
			</footer>
		</div>
		<div v-else class="onboarding-shell">
			<header>
				<span>{{ $t('blockera.localized.ru.df2f322b05b5') }}</span>
				<h2>{{ $t('blockera.localized.ru.6c5732660a75') }}</h2>
				<p>{{ $t('blockera.localized.ru.e8003aff40e6') }}</p>
				<div
					class="onboarding-progress"
					:aria-label="$t('blockera.dynamic.acdeb5d0af8a', { progress })"
				>
					<i :style="{ width: `${progress}%` }" />
				</div>
			</header>

			<ol class="onboarding-steps">
				<li
					v-for="(step, index) in steps"
					:key="step.title"
					:class="{ active: currentStep === index, complete: completed.has(index) }"
				>
					<button type="button" @click="currentStep = index">
						<component :is="completed.has(index) ? CheckIcon : step.icon" aria-hidden="true" />
						<span
							><strong>{{ index + 1 }}. {{ $t(step.title) }}</strong
							><small>{{ $t(step.description) }}</small></span
						>
					</button>
				</li>
			</ol>

			<footer>
				<Button @click="skipStep">{{ $t('blockera.localized.ru.790dd71e7912') }}</Button>
				<Button v-if="completed.size < steps.length" color="primary" @click="runStep">
					{{ $t(steps[currentStep].action) }} <RightArrowIcon />
				</Button>
				<Button v-else color="primary" @click="finish"
					><CheckIcon /> {{ $t('blockera.localized.ru.5b1713041f7b') }}</Button
				>
			</footer>
		</div>
	</ModalWrapper>
</template>

<style scoped lang="scss">
.language-shell {
	width: min(44rem, calc(100vw - 3rem));
	padding: 1.15rem;
	display: grid;
	gap: 1rem;
}
.language-header {
	display: flex;
	align-items: center;
	gap: 1rem;
}
.language-mark {
	width: 3.2rem;
	height: 3.2rem;
	flex: 0 0 3.2rem;
	display: grid;
	place-items: center;
	border: 1px solid var(--blockera-border, #4a355e);
	border-radius: var(--radius-lg);
	background: var(--color-raised-bg);
	color: var(--blockera-accent, #c084fc);
}
.language-mark svg {
	width: 1.8rem;
	height: 1.8rem;
}
.language-eyebrow {
	color: var(--blockera-accent, #c084fc);
	font-size: 0.72rem;
	font-weight: 700;
}
.language-header h2 {
	margin: 0.25rem 0;
}
.language-header p {
	color: var(--color-secondary);
	margin: 0;
}
.language-options {
	border: none;
	padding: 0.2rem;
	margin: 0 -0.2rem;
	min-width: 0;
	max-height: min(23rem, 49vh);
	overflow-y: auto;
	display: grid;
	grid-template-columns: repeat(3, minmax(0, 1fr));
	gap: 0.45rem;
}
.language-option {
	position: relative;
	min-height: 2.45rem;
	display: flex;
	align-items: center;
	gap: 0.5rem;
	padding: 0.55rem 0.7rem;
	color: var(--color-base);
	background: var(--color-raised-bg);
	border: 1px solid var(--blockera-border, var(--color-button-bg));
	border-radius: var(--radius-md);
	cursor: pointer;
}
.language-option.selected {
	border-color: var(--blockera-accent, #c084fc);
	background: color-mix(in srgb, var(--blockera-accent, #c084fc) 10%, var(--color-raised-bg));
}
.language-option:focus-within {
	outline: 2px solid var(--blockera-focus, #e879f9);
	outline-offset: 1px;
}
.language-option input {
	position: absolute;
	width: 1px;
	height: 1px;
	opacity: 0;
	margin: 0;
}
.language-option span {
	flex: 1;
	overflow-wrap: anywhere;
}
.language-option > svg {
	width: 1.1rem;
	height: 1.1rem;
	flex-shrink: 0;
	color: var(--blockera-accent, #c084fc);
}
.language-footer {
	display: flex;
	justify-content: flex-end;
	align-items: center;
	gap: 0.75rem;
}
.language-error {
	color: var(--color-red, #f87171);
	margin: 0 auto 0 0;
	font-size: 0.85rem;
}
@media (max-width: 850px) {
	.language-options {
		grid-template-columns: repeat(2, minmax(0, 1fr));
	}
}
@media (max-width: 650px) {
	.language-options {
		grid-template-columns: 1fr;
	}
}

.onboarding-shell {
	width: min(46rem, calc(100vw - 4rem));
	display: grid;
	gap: 1.25rem;
	padding: 1.25rem;
}
.onboarding-shell header > span {
	color: var(--blockera-accent, #c084fc);
	font-size: 0.7rem;
	font-weight: 800;
	letter-spacing: 0.14em;
}
.onboarding-shell h2 {
	margin: 0.35rem 0;
}
.onboarding-shell p {
	margin: 0;
	color: var(--color-secondary);
}
.onboarding-progress {
	height: 0.35rem;
	margin-top: 1rem;
	overflow: hidden;
	border-radius: 999px;
	background: var(--color-button-bg);
}
.onboarding-progress i {
	display: block;
	height: 100%;
	background: var(--blockera-accent, #a855f7);
	transition: width 180ms ease;
}
.onboarding-steps {
	display: grid;
	gap: 0.65rem;
	margin: 0;
	padding: 0;
	list-style: none;
}
.onboarding-steps button {
	width: 100%;
	min-height: 4.5rem;
	display: flex;
	align-items: center;
	gap: 0.85rem;
	padding: 0.85rem;
	color: var(--color-base);
	text-align: left;
	border: 1px solid var(--color-button-bg);
	border-radius: var(--radius-lg);
	background: var(--color-raised-bg);
	cursor: pointer;
}
.onboarding-steps li.active button {
	border-color: var(--blockera-focus, #e879f9);
	box-shadow: 0 0 0 1px var(--blockera-focus, #e879f9);
}
.onboarding-steps li.complete button {
	border-color: var(--blockera-success, #62d49b);
}
.onboarding-steps svg {
	width: 1.5rem;
	color: var(--blockera-accent, #c084fc);
}
.onboarding-steps span {
	display: grid;
	gap: 0.25rem;
}
.onboarding-steps small {
	color: var(--color-secondary);
}
.onboarding-shell footer {
	display: flex;
	justify-content: flex-end;
	gap: 0.75rem;
}
</style>
