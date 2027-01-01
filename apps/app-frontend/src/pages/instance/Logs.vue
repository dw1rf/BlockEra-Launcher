<template>
	<Card class="log-card blockera-log-card">
		<CrashDiagnosisCard
			v-if="diagnosis"
			:diagnosis="diagnosis"
			:profile="instance.name || instance.path"
			:log="selectedLogText"
		/>
		<div class="button-row">
			<DropdownSelect
				v-model="selectedLogIndex"
				:default-value="0"
				:name="$t('blockera.localized.ru.2ab7669bfcf6')"
				:options="logs.map((_, index) => index)"
				:display-name="(option) => logs[option]?.name"
				:disabled="logs.length === 0"
			/>
			<div class="button-group">
				<Button :disabled="!logs[selectedLogIndex]" @click="copyLog()">
					<ClipboardCopyIcon v-if="!copied" />
					<CheckIcon v-else />
					{{
						copied
							? $t('blockera.localized.ru.8922542f90c1')
							: $t('blockera.localized.ru.4a05d8619ded')
					}}
				</Button>
				<Button
					color="primary"
					:disabled="offline || !logs[selectedLogIndex] || sharing"
					@click="share"
				>
					<ShareIcon aria-hidden="true" />
					{{
						sharing
							? $t('blockera.localized.ru.4cbdc4d6d28e')
							: $t('blockera.localized.ru.99ce26e80688')
					}}
				</Button>
				<Button
					v-if="logs[selectedLogIndex] && logs[selectedLogIndex].live === true"
					@click="clearLiveLog()"
				>
					<TrashIcon aria-hidden="true" />
					{{ $t('blockera.localized.ru.98b2073ed181') }}
				</Button>

				<Button
					v-else
					:disabled="!logs[selectedLogIndex] || logs[selectedLogIndex].live === true"
					color="danger"
					@click="deleteLog()"
				>
					<TrashIcon aria-hidden="true" />
					{{ $t('blockera.ui.e963907dac5c') }}
				</Button>
			</div>
		</div>
		<p v-if="shareError" class="log-action-error" role="alert">
			{{ shareError }}
			<button type="button" @click="share">{{ $t('blockera.ui.042c862e4467') }}</button>
		</p>
		<div class="button-row">
			<input
				id="text-filter"
				v-model="searchFilter"
				autocomplete="off"
				type="text"
				class="text-filter"
				:placeholder="$t('blockera.localized.ru.a6cb19b2ba77')"
			/>
			<div class="filter-group">
				<Checkbox
					v-for="level in levels"
					:key="level.toLowerCase()"
					v-model="levelFilters[level.toLowerCase()]"
					class="filter-checkbox"
				>
					{{ $t(logLevelKeys[level]) }}
				</Checkbox>
			</div>
		</div>
		<div class="log-text">
			<RecycleScroller
				v-slot="{ item }"
				ref="logContainer"
				class="scroller"
				:items="displayProcessedLogs"
				direction="vertical"
				:item-size="20"
				key-field="id"
				buffer="200"
			>
				<div class="user no-wrap">
					<span :style="{ color: item.prefixColor, 'font-weight': item.weight }">{{
						item.prefix
					}}</span>
					<span :style="{ color: item.textColor }">{{ item.text }}</span>
				</div>
			</RecycleScroller>
		</div>
		<ShareModalWrapper
			ref="shareModal"
			:header="$t('blockera.localized.ru.d02934afbbc6')"
			:share-title="$t('blockera.ui.final.da5600822e2f')"
			:share-text="$t('blockera.ui.final.d73b93b57847')"
			:open-in-new-tab="false"
			link
		/>
	</Card>
</template>

<script setup>
import { launcherMessage } from '@/helpers/launcher-language'
import 'vue-virtual-scroller/dist/vue-virtual-scroller.css'

import { CheckIcon, ClipboardCopyIcon, ShareIcon, TrashIcon } from '@modrinth/assets'
import { Button, Card, Checkbox, DropdownSelect, injectNotificationManager } from '@modrinth/ui'
import dayjs from 'dayjs'
import isToday from 'dayjs/plugin/isToday'
import isYesterday from 'dayjs/plugin/isYesterday'
import { ofetch } from 'ofetch'
import { computed, nextTick, onBeforeUnmount, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { RecycleScroller } from 'vue-virtual-scroller'

import CrashDiagnosisCard from '@/components/ui/CrashDiagnosisCard.vue'
import { diagnoseCrash, redactDiagnosticReport } from '@/helpers/crash-diagnostics'
import ShareModalWrapper from '@/components/ui/modal/ShareModalWrapper.vue'
import { process_listener } from '@/helpers/events.js'
import {
	delete_logs_by_filename,
	get_latest_log_cursor,
	get_logs,
	get_output_by_filename,
} from '@/helpers/logs.js'
import { get_by_profile_path } from '@/helpers/process.js'

dayjs.extend(isToday)
dayjs.extend(isYesterday)

const { handleError } = injectNotificationManager()
const route = useRoute()

const props = defineProps({
	instance: {
		type: Object,
		default() {
			return {}
		},
	},
	options: {
		type: Object,
		default() {
			return {}
		},
	},
	offline: {
		type: Boolean,
		default() {
			return false
		},
	},
	playing: {
		type: Boolean,
		default() {
			return false
		},
	},
	versions: {
		type: Array,
		required: true,
	},
	installed: {
		type: Boolean,
		default() {
			return false
		},
	},
})

const currentLiveLog = ref(null)
const currentLiveLogCursor = ref(0)
const emptyText = () => [
	launcherMessage('blockera.ui.final.4fa98a3bfc28'),
	launcherMessage('blockera.ui.final.8a664ef9a5da'),
]

const logs = ref([])

const logsColored = true

const selectedLogIndex = ref(0)
const selectedLogText = computed(() => logs.value[selectedLogIndex.value]?.stdout || '')
const diagnosis = computed(() =>
	logs.value[selectedLogIndex.value]?.live ? null : diagnoseCrash(selectedLogText.value),
)
const copied = ref(false)
const sharing = ref(false)
const shareError = ref('')
const logContainer = ref(null)
const interval = ref(null)
const userScrolled = ref(false)
const isAutoScrolling = ref(false)
const shareModal = ref(null)

const logLevelKeys = {
	Comment: 'blockera.ui.final.829038c9ec94',
	Error: 'blockera.localized.7f2f6a15cf8d',
	Warn: 'blockera.ui.final.e48b13edc15f',
	Info: 'blockera.ui.final.e2a01094ae60',
	Debug: 'blockera.ui.final.8669d1109dc7',
	Trace: 'blockera.ui.final.3b6543f61554',
}
const levels = Object.keys(logLevelKeys)
const levelFilters = ref({})
levels.forEach((level) => {
	levelFilters.value[level.toLowerCase()] = true
})
const searchFilter = ref('')

function shouldDisplay(processedLine) {
	if (!processedLine.level) {
		return true
	}

	if (!levelFilters.value[processedLine.level.toLowerCase()]) {
		return false
	}
	if (searchFilter.value !== '') {
		if (!processedLine.text.toLowerCase().includes(searchFilter.value.toLowerCase())) {
			return false
		}
	}
	return true
}

// Selects from the processed logs which ones should be displayed (shouldDisplay)
// In addition, splits each line by \n. Each split line is given the same properties as the original line
const displayProcessedLogs = computed(() => {
	return processedLogs.value.filter((l) => shouldDisplay(l))
})

const processedLogs = computed(() => {
	// split based on newline and timestamp lookahead
	// (not just newline because of multiline messages)
	const splitPattern = /\n(?=(?:#|\[\d\d:\d\d:\d\d\]))/

	const lines = logs.value[selectedLogIndex.value]?.stdout?.split(splitPattern) || []
	const processed = []
	let id = 0
	for (let i = 0; i < lines.length; i++) {
		// Then split off of \n.
		// Lines that are not the first have prefix = null
		const text = getLineText(lines[i])
		const prefix = getLinePrefix(lines[i])
		const prefixColor = getLineColor(lines[i], true)
		const textColor = getLineColor(lines[i], false)
		const weight = getLineWeight(lines[i])
		const level = getLineLevel(lines[i])
		text.split('\n').forEach((line, index) => {
			processed.push({
				id: id,
				text: line,
				prefix: index === 0 ? prefix : null,
				prefixColor: prefixColor,
				textColor: textColor,
				weight: weight,
				level: level,
			})
			id += 1
		})
	}
	return processed
})

async function getLiveStdLog() {
	if (route.params.id) {
		const processes = await get_by_profile_path(route.params.id).catch((error) => {
			handleError(error)
			return []
		})
		let returnValue
		if (processes.length === 0) {
			returnValue = emptyText().join('\n')
		} else {
			const logCursor = await get_latest_log_cursor(
				props.instance.path,
				currentLiveLogCursor.value,
			).catch((error) => {
				handleError(error)
				return null
			})
			if (!logCursor)
				return {
					name: launcherMessage('blockera.ui.final.baf28d53c609'),
					stdout: emptyText().join('\n'),
					live: true,
				}
			if (logCursor.new_file) {
				currentLiveLog.value = ''
			}
			currentLiveLog.value = currentLiveLog.value + logCursor.output
			currentLiveLogCursor.value = logCursor.cursor
			returnValue = currentLiveLog.value
		}
		return {
			name: launcherMessage('blockera.ui.final.baf28d53c609'),
			stdout: returnValue,
			live: true,
		}
	}
	return null
}

async function getLogs() {
	return (
		await get_logs(props.instance.path, true).catch((error) => {
			handleError(error)
			return []
		})
	)
		.filter(
			// filter out latest_stdout.log or anything without .log in it
			(log) =>
				log.filename !== 'latest_stdout.log' &&
				log.filename !== 'latest_stdout' &&
				log.stdout !== '' &&
				(log.filename.includes('.log') || log.filename.endsWith('.txt')),
		)
		.map((log) => {
			log.name = log.filename || launcherMessage('project.environment.tag.unknown')
			log.stdout = null
			return log
		})
}

async function setLogs() {
	const [liveStd, allLogs] = await Promise.all([getLiveStdLog(), getLogs()])
	logs.value = [liveStd, ...allLogs].filter(Boolean)
	selectedLogIndex.value = !props.playing && allLogs.length ? 1 : 0
}

const copyLog = async () => {
	if (logs.value.length > 0 && logs.value[selectedLogIndex.value]) {
		try {
			await navigator.clipboard.writeText(logs.value[selectedLogIndex.value].stdout)
			copied.value = true
		} catch (error) {
			copied.value = false
			handleError(error)
		}
	}
}

const redactLog = redactDiagnosticReport

const share = async () => {
	const selected = logs.value[selectedLogIndex.value]
	if (!selected || sharing.value) return
	const sanitized = redactLog(selected.stdout)
	const redacted = sanitized !== selected.stdout
	if (
		!window.confirm(
			launcherMessage('blockera.ui.final.5b908a9701aa', { count: sanitized.length }) +
				(redacted ? ' ' + launcherMessage('blockera.ui.final.19b5e790d8d7') : '') +
				' ' +
				launcherMessage('blockera.ui.final.9e5f2c1fd1d2'),
		)
	)
		return

	sharing.value = true
	shareError.value = ''
	try {
		const url = await ofetch('https://api.mclo.gs/1/log', {
			method: 'POST',
			headers: {
				'Content-Type': 'application/x-www-form-urlencoded',
			},
			body: `content=${encodeURIComponent(sanitized)}`,
		})
		if (!url?.url) throw new Error(launcherMessage('blockera.ui.final.f7cb694de479'))
		shareModal.value.show(url.url)
	} catch (error) {
		shareError.value = error instanceof Error ? error.message : String(error)
		handleError(error)
	} finally {
		sharing.value = false
	}
}

watch(
	() => logs.value[selectedLogIndex.value],
	async (selected) => {
		copied.value = false
		userScrolled.value = false
		if (!selected || selected.live || (selected.stdout !== null && !selected.loadFailed)) return
		selected.loadFailed = false
		selected.stdout = launcherMessage('blockera.localized.33ce417454bf')
		try {
			const output = await get_output_by_filename(
				props.instance.path,
				selected.log_type,
				selected.filename,
			)
			selected.stdout = output
		} catch (error) {
			selected.loadFailed = true
			selected.stdout = launcherMessage('blockera.ui.final.826312712b31')
			handleError(error)
		}
	},
)

const deleteLog = async () => {
	if (logs.value[selectedLogIndex.value] && selectedLogIndex.value !== 0) {
		if (
			!window.confirm(
				launcherMessage('blockera.ui.final.d096f6958ae8', {
					name: logs.value[selectedLogIndex.value].name,
				}),
			)
		)
			return
		const deleteIndex = selectedLogIndex.value
		try {
			await delete_logs_by_filename(
				props.instance.path,
				logs.value[deleteIndex].log_type,
				logs.value[deleteIndex].filename,
			)
			selectedLogIndex.value = Math.max(0, deleteIndex - 1)
			await setLogs()
		} catch (error) {
			handleError(error)
		}
	}
}

const clearLiveLog = async () => {
	currentLiveLog.value = ''
	// does not reset cursor
}

const isLineLevel = (text, level) => {
	if ((text.includes('/INFO') || text.includes('[System] [CHAT]')) && level === 'info') {
		return true
	}

	if (text.includes('/WARN') && level === 'warn') {
		return true
	}

	if (text.includes('/DEBUG') && level === 'debug') {
		return true
	}

	if (text.includes('/TRACE') && level === 'trace') {
		return true
	}

	const errorTriggers = ['/ERROR', 'Exception:', ':?]', 'Error', '[thread', '	at']
	if (level === 'error') {
		for (const trigger of errorTriggers) {
			if (text.includes(trigger)) return true
		}
	}

	if (text.trim()[0] === '#' && level === 'comment') {
		return true
	}
	return false
}

const getLineWeight = (text) => {
	if (
		!logsColored ||
		isLineLevel(text, 'info') ||
		isLineLevel(text, 'debug') ||
		isLineLevel(text, 'trace')
	) {
		return 'normal'
	}

	if (isLineLevel(text, 'error') || isLineLevel(text, 'warn')) {
		return 'bold'
	}
}

const getLineLevel = (text) => {
	for (const level of levels) {
		if (isLineLevel(text, level.toLowerCase())) {
			return level
		}
	}
}

const getLineColor = (text, prefix) => {
	if (isLineLevel(text, 'comment')) {
		return 'var(--color-green)'
	}

	if (!logsColored || text.includes('[System] [CHAT]')) {
		return 'var(--color-white)'
	}
	if (
		(isLineLevel(text, 'info') || isLineLevel(text, 'debug') || isLineLevel(text, 'trace')) &&
		prefix
	) {
		return 'var(--color-blue)'
	}
	if (isLineLevel(text, 'warn')) {
		return 'var(--color-orange)'
	}
	if (isLineLevel(text, 'error')) {
		return 'var(--color-red)'
	}
}

const getLinePrefix = (text) => {
	if (text.includes(']:')) {
		return text.split(']:')[0] + ']:'
	}
}

const getLineText = (text) => {
	if (text.includes(']:')) {
		if (text.split(']:').length > 2) {
			return text.split(']:').slice(1).join(']:')
		}
		return text.split(']:')[1]
	} else {
		return text
	}
}

function handleUserScroll() {
	if (!isAutoScrolling.value) {
		userScrolled.value = true
	}
}

interval.value = setInterval(async () => {
	if (logs.value.length > 0) {
		logs.value[0] = await getLiveStdLog()
		const scroll = logContainer.value.getScroll()

		// Allow resetting of userScrolled if the user scrolls to the bottom
		if (selectedLogIndex.value === 0) {
			if (scroll.end >= logContainer.value.$el.scrollHeight - 10) userScrolled.value = false
			if (!userScrolled.value) {
				await nextTick()
				isAutoScrolling.value = true
				logContainer.value.scrollToItem(displayProcessedLogs.value.length - 1)
				setTimeout(() => (isAutoScrolling.value = false), 50)
			}
		}
	}
}, 250)

let unlistenProcesses = () => {}
let disposed = false

onMounted(async () => {
	void setLogs()
	const stop = await process_listener(async (event) => {
		if (disposed) return
		if (event.profile_path_id !== props.instance.path) return
		if (event.event === 'launched') {
			currentLiveLog.value = ''
			currentLiveLogCursor.value = 0
			selectedLogIndex.value = 0
		}
		if (event.event === 'finished') {
			currentLiveLog.value = ''
			currentLiveLogCursor.value = 0
			userScrolled.value = false
			await setLogs()
			selectedLogIndex.value = 1
		}
	})
	if (disposed) stop()
	else unlistenProcesses = stop
	logContainer.value?.$el.addEventListener('scroll', handleUserScroll)
})

onBeforeUnmount(() => {
	logContainer.value?.$el.removeEventListener('scroll', handleUserScroll)
})
onUnmounted(() => {
	disposed = true
	clearInterval(interval.value)
	unlistenProcesses()
})
</script>

<style scoped lang="scss">
.log-action-error {
	color: var(--blockera-danger);
}
.log-action-error button {
	margin-left: 0.5rem;
	color: inherit;
	border: 0;
	background: transparent;
	text-decoration: underline;
	cursor: pointer;
}
.log-card {
	display: flex;
	flex-direction: column;
	gap: 1rem;
	height: min(650px, calc(100vh - 330px));
	min-height: 430px;
}

.blockera-log-card {
	padding: 0;
	background: transparent;
	border: 0;
	box-shadow: none;

	:deep(button),
	:deep(.dropdown-select) {
		border-radius: 10px;
	}
	.text-filter {
		min-height: 40px;
		padding: 0 13px;
		color: #f3f0f7;
		background: rgba(8, 12, 20, 0.74);
		border: 1px solid transparent;
		border-radius: 11px;
		outline: none;
	}
	.text-filter:focus {
		border-color: rgba(176, 89, 255, 0.5);
	}
}

.button-row {
	display: flex;
	flex-direction: row;
	justify-content: space-between;
	gap: 0.5rem;
}

.button-group {
	display: flex;
	flex-direction: row;
	gap: 0.5rem;
}

.log-text {
	width: 100%;
	height: 100%;
	font-family: var(--mono-font);
	background: rgba(5, 8, 15, 0.8);
	color: var(--color-contrast);
	border-top: 1px solid rgba(255, 255, 255, 0.12);
	padding-top: 1.5rem;
	overflow-x: auto; /* Enables horizontal scrolling */
	overflow-y: hidden; /* Disables vertical scrolling on this wrapper */
	white-space: nowrap; /* Keeps content on a single line */
	white-space: normal;
	color-scheme: dark;
}

.filter-checkbox {
	margin-bottom: 0.3rem;
	font-size: 1rem;

	svg {
		display: flex;
		align-self: center;
		justify-self: center;
	}
}

.filter-group {
	display: flex;
	padding: 0.6rem;
	flex-direction: row;
	overflow: auto;
	gap: 0.5rem;

	&::-webkit-scrollbar-track,
	&::-webkit-scrollbar-thumb {
		border-radius: 10px;
	}
}

:deep(.vue-recycle-scroller__item-wrapper) {
	overflow: visible; /* Enables horizontal scrolling */
}

:deep(.vue-recycle-scroller) {
	&::-webkit-scrollbar-corner {
		background-color: var(--color-bg);
		border-radius: 0 0 10px 0;
	}
}

.scroller {
	height: 100%;
}

.user {
	height: 32%;
	padding: 0 1.5rem;
	display: flex;

	align-items: center;
	user-select: text;
}
</style>
