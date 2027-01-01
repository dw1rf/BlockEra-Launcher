<script setup lang="ts">
import { launcherMessage } from '@/helpers/launcher-language'
import { computed, ref, watch } from 'vue'
import { crashReport, type CrashDiagnosis } from '@/helpers/crash-diagnostics'
const diagnosisKeys: Record<string, string> = {
	Высокая: 'blockera.dynamic.3670a3f8df74',
	Средняя: 'blockera.dynamic.7b84ec2fed83',
	Низкая: 'blockera.dynamic.26d28f1fd0eb',
	'Игра завершилась с ошибкой': 'blockera.dynamic.e6a1caac5f4d',
	'Журнал не содержит достаточно данных для определения причины.': 'blockera.dynamic.31c74360d21f',
	'Откройте журнал или скопируйте отчёт для разбора.': 'blockera.dynamic.22b4f3bb9b22',
	'Не хватило памяти': 'blockera.dynamic.473de0903ef2',
	'Java сообщила об ошибке выделения памяти.': 'blockera.dynamic.60b17218e58b',
	'Проверьте лимит памяти профиля и свободную память компьютера. Слишком большой лимит тоже может мешать запуску.':
		'blockera.dynamic.d84c8bfe9fda',
	'Не подходит версия Java': 'blockera.dynamic.6afab6020fdb',
	'Игра или один из модов требует более новую Java.': 'blockera.dynamic.7ddd0ca02814',
	'Выберите Java, подходящую версии Minecraft и загрузчику, в настройках сборки.':
		'blockera.dynamic.fd5da4927e78',
	'Проблема с зависимостями модов': 'blockera.dynamic.93412ae23025',
	'Загрузчик обнаружил несовместимые версии или отсутствующие зависимости.':
		'blockera.dynamic.427b71356de2',
	'Сверьте перечисленные в журнале требования с версиями установленных модов.':
		'blockera.dynamic.d4112f1010f2',
	'Ошибка при загрузке модов': 'blockera.dynamic.0d5ae7f7f8e7',
	'Сбой произошёл при применении изменений мода или вызове его кода. Взаимодействие нескольких модов также возможно.':
		'blockera.dynamic.dd4d1101c5f8',
	'Проверьте версии указанных модов и загрузчика. Изменения удобнее проверять на копии сборки.':
		'blockera.dynamic.b1108812d161',
	'Не удалось запустить графику': 'blockera.dynamic.092f6404fc16',
	'В журнале есть ошибка создания графического контекста.': 'blockera.dynamic.abe6a0f32c01',
	'Проверьте драйвер видеокарты и выбранный графический адаптер.': 'blockera.dynamic.3893c8e5de51',
}
const props = defineProps<{ diagnosis: CrashDiagnosis; profile: string; log: string }>()
const report = computed(() => crashReport(props.diagnosis, props.profile, props.log))
const copied = ref(false)
const copyError = ref('')
watch(report, () => {
	copied.value = false
	copyError.value = ''
})
async function copy() {
	try {
		await navigator.clipboard.writeText(report.value)
		copied.value = true
	} catch {
		copyError.value = launcherMessage('blockera.dynamic.ca4a689318e2')
	}
}
</script>
<template>
	<section class="crash-diagnosis" :aria-label="$t('blockera.localized.ru.0b90c7381ff5')">
		<h3>
			{{ diagnosisKeys[diagnosis.title] ? $t(diagnosisKeys[diagnosis.title]) : diagnosis.title }}
		</h3>
		<p>
			<strong>{{
				$t('blockera.dynamic.0e0e0292ac83', {
					level: $t(diagnosisKeys[diagnosis.confidence]).toLowerCase(),
				})
			}}</strong>
		</p>
		<p>
			{{
				diagnosisKeys[diagnosis.explanation]
					? $t(diagnosisKeys[diagnosis.explanation])
					: diagnosis.explanation
			}}
		</p>
		<p>
			{{
				diagnosisKeys[diagnosis.suggestion]
					? $t(diagnosisKeys[diagnosis.suggestion])
					: diagnosis.suggestion
			}}
		</p>
		<p v-if="diagnosis.exitCode !== null">
			{{ $t('blockera.dynamic.803e38ef9354', { code: diagnosis.exitCode }) }}
		</p>
		<template v-if="diagnosis.suspectedMods.length"
			><p>
				{{ $t('blockera.localized.ru.df3449d99775') }}
				<strong>{{ diagnosis.suspectedMods.join(', ') }}</strong>
			</p>
			<p>{{ $t('blockera.localized.ru.10f82283eb0f') }}</p></template
		>
		<p v-else>{{ $t('blockera.localized.ru.5855818fc05b') }}</p>
		<details v-if="diagnosis.evidence.length">
			<summary>{{ $t('blockera.localized.ru.07a0c439f469') }}</summary>
			<pre>{{ diagnosis.evidence.join('\n') }}</pre>
		</details>
		<button type="button" @click="copy">
			{{
				copied ? $t('blockera.localized.ru.8922542f90c1') : $t('blockera.localized.ru.b838a7f56822')
			}}
		</button>
		<p v-if="copyError" role="alert">{{ copyError }}</p>
		<details>
			<summary>{{ $t('blockera.localized.ru.37ab03a9442d') }}</summary>
			<pre>{{ report }}</pre>
		</details>
		<small>{{ $t('blockera.localized.ru.e97970bff1e1') }}</small>
	</section>
</template>
<style scoped>
.crash-diagnosis {
	padding: 1rem;
	border: 1px solid var(--color-divider);
	border-radius: 1rem;
	background: var(--color-bg);
}
h3 {
	margin-top: 0;
}
pre {
	white-space: pre-wrap;
	overflow-wrap: anywhere;
	max-height: 16rem;
	overflow: auto;
}
button {
	margin: 0.75rem 0;
	padding: 0.65rem 1rem;
	border-radius: 0.5rem;
	background: var(--color-button-bg);
	font-weight: 600;
}
button:focus-visible,
summary:focus-visible {
	outline: 2px solid var(--color-brand);
	outline-offset: 3px;
}
small {
	display: block;
	margin-top: 0.75rem;
}
</style>
