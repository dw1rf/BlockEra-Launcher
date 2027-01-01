<script setup lang="ts">
import { DownloadIcon, ImageIcon, RotateClockwiseIcon, XIcon } from '@modrinth/assets'
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import {
	BACKGROUNDS,
	CAMERA_PRESETS,
	FRAME_PRESETS,
	LIGHTING_PRESETS,
	POSES,
	type BackgroundPreset,
	type CameraPreset,
	type LightingPreset,
	type PosePreset,
	type FramePreset,
	previewSize,
	recordingFormat,
} from '@/helpers/rendering/skin-media'
import {
	detectSkinEncoder,
	encodeTurntable,
	type EncoderChoice,
	recordTurntable,
	saveSkinMedia,
} from '@/helpers/rendering/skin-media-export'
import { SkinMediaRenderer } from '@/helpers/rendering/skin-media-renderer'
import type { SkinModel } from '@/helpers/skins'

const props = defineProps<{
	texture: HTMLCanvasElement
	variant: SkinModel
	revision: number
	name?: string
}>()
const emit = defineEmits<{ close: [] }>()
const { t } = useI18n()
const tr = (key: string) => t('blockera.skin-media.' + key)
const dialog = useTemplateRef('dialog')
const canvas = useTemplateRef('canvas')
const frame = ref<FramePreset>(FRAME_PRESETS[0])
const pose = ref<PosePreset>('stand')
const background = ref<BackgroundPreset>('violet')
const lighting = ref<LightingPreset>('studio')
const camera = ref<CameraPreset>('front')
const floor = ref(true)
const showName = ref(false)
const loading = ref(true)
const previewFailed = ref(false)
const status = ref<'idle' | 'rendering' | 'recording' | 'saving'>('idle')
const message = ref('')
const error = ref('')
const progress = ref(0)
const busy = computed(() => status.value !== 'idle')
const videoEncoding =
	typeof MediaRecorder !== 'undefined' &&
	typeof HTMLCanvasElement.prototype.captureStream === 'function'
		? recordingFormat((mime) => MediaRecorder.isTypeSupported(mime))
		: undefined
const deterministicEncoding = ref<EncoderChoice>()
const canRecord = computed(() => !!deterministicEncoding.value || !!videoEncoding)
const displayVideoFormat = computed(() =>
	deterministicEncoding.value ? 'WEBM' : videoEncoding?.format.toUpperCase(),
)
let encoderRequest = 0
async function checkEncoder() {
	const request = ++encoderRequest
	deterministicEncoding.value = undefined
	const choice = await detectSkinEncoder(frame.value.width, frame.value.height)
	if (request === encoderRequest && mounted) deterministicEncoding.value = choice
}
const frameStyle = computed(() => ({ '--frame-ratio': frame.value.width / frame.value.height }))
let studio: SkinMediaRenderer | undefined
let abortRecording: AbortController | undefined
let mounted = false
let modelRequest = 0
let previousFocus: HTMLElement | null = null

function resizePreview() {
	const size = previewSize(frame.value)
	studio?.setSize(size.width, size.height)
}
function resetCamera() {
	studio?.setCamera(camera.value)
}
function selectFrame(event: Event) {
	const next = FRAME_PRESETS.find((item) => item.id === (event.target as HTMLSelectElement).value)
	if (next) frame.value = next
}
function close() {
	if (busy.value) return
	emit('close')
}
function onCancel(event: Event) {
	event.preventDefault()
	if (status.value === 'recording') abortRecording?.abort()
	else close()
}
async function loadModel() {
	if (!studio) return
	const request = ++modelRequest
	loading.value = true
	previewFailed.value = false
	try {
		await studio.setModel(props.variant, props.texture)
	} catch {
		if (request === modelRequest && mounted) previewFailed.value = true
	} finally {
		if (request === modelRequest && mounted) loading.value = false
	}
}
function startExport(next: 'recording' | 'rendering') {
	if (!studio || busy.value || loading.value || previewFailed.value) return false
	status.value = next
	message.value = ''
	error.value = ''
	progress.value = 0
	studio.controls.enabled = false
	studio.setSize(frame.value.width, frame.value.height)
	return true
}
function finishExport() {
	if (studio) {
		studio.setAngle(0)
		studio.setBackground(background.value)
		resizePreview()
		studio.controls.enabled = true
	}
	status.value = 'idle'
	progress.value = 0
}
async function exportImage() {
	if (!startExport('rendering') || !studio) return
	try {
		const blob = await studio.png()
		if (!mounted) return
		status.value = 'saving'
		if (await saveSkinMedia(blob, 'png')) message.value = tr('saved')
	} catch {
		error.value = tr('export-error')
	} finally {
		if (mounted) finishExport()
	}
}
async function exportVideo() {
	if (!canRecord.value || !startExport('recording') || !studio || !canvas.value) return
	const scene = studio
	const controller = new AbortController()
	abortRecording = controller
	if (background.value === 'transparent') scene.setBackground('night')
	try {
		const draw = (angle: number) => scene.setAngle(angle)
		const update = (ratio: number) => (progress.value = ratio)
		const element = canvas.value
		const choice = deterministicEncoding.value
		let video
		if (choice) {
			try {
				video = await encodeTurntable(element, choice, draw, update, controller.signal)
			} catch (error) {
				// Codec support probes can succeed even if runtime encoding is unavailable.
				if (!videoEncoding || controller.signal.aborted) throw error
				deterministicEncoding.value = undefined
				video = await recordTurntable(element, videoEncoding, draw, update, controller.signal)
			}
		} else if (videoEncoding) {
			video = await recordTurntable(element, videoEncoding, draw, update, controller.signal)
		} else {
			throw new Error('Video encoding unavailable')
		}
		if (!mounted || controller.signal.aborted) return
		status.value = 'saving'
		if (await saveSkinMedia(video.blob, video.format)) message.value = tr('saved')
	} catch {
		if (!controller.signal.aborted) {
			error.value = status.value === 'recording' ? tr('recording-error') : tr('export-error')
		}
	} finally {
		abortRecording = undefined
		if (mounted) finishExport()
	}
}
function backgroundStyle(item: (typeof BACKGROUNDS)[number]) {
	return item.colors
		? { background: 'linear-gradient(180deg, ' + item.colors.join(', ') + ')' }
		: {}
}

onMounted(() => {
	mounted = true
	previousFocus = document.activeElement as HTMLElement | null
	dialog.value?.showModal()
	void checkEncoder()
	if (!canvas.value) return
	try {
		studio = new SkinMediaRenderer(canvas.value, props.texture)
		resizePreview()
		studio.setLighting(lighting.value)
		void loadModel()
	} catch {
		previewFailed.value = true
		loading.value = false
	}
})
watch(
	() => props.variant,
	() => {
		if (!busy.value) void loadModel()
	},
)
watch(
	() => [props.texture, props.revision],
	() => studio?.setTexture(props.texture),
)
watch(frame, () => {
	void checkEncoder()
	resizePreview()
	resetCamera()
})
watch(pose, (value) => studio?.setPose(value))
watch(background, (value) => studio?.setBackground(value))
watch(lighting, (value) => studio?.setLighting(value))
watch(camera, resetCamera)
watch(floor, (value) => studio?.setFloor(value))
watch(
	() => [showName.value, props.name],
	() => studio?.setName(showName.value ? props.name : undefined),
)
onBeforeUnmount(() => {
	mounted = false
	modelRequest++
	encoderRequest++
	abortRecording?.abort()
	dialog.value?.close()
	studio?.dispose()
	studio = undefined
	previousFocus?.focus({ preventScroll: true })
})
</script>

<template>
	<Teleport to="body">
		<dialog ref="dialog" class="skin-media-studio" :aria-label="tr('title')" @cancel="onCancel">
			<header class="media-header">
				<div class="media-title">
					<small>BLOCKERA STUDIO</small>
					<h2>{{ tr('title') }}</h2>
				</div>
				<label class="frame-picker">
					<span>{{ tr('frame') }}</span>
					<select :value="frame.id" :disabled="busy" @change="selectFrame">
						<option v-for="item in FRAME_PRESETS" :key="item.id" :value="item.id">
							{{ tr(item.id) }} · {{ item.width }} × {{ item.height }}
						</option>
					</select>
				</label>
				<button
					type="button"
					class="close-button"
					:aria-label="tr('close')"
					:title="tr('close')"
					:disabled="busy"
					@click="close"
				>
					<XIcon />
				</button>
			</header>

			<div class="media-workspace">
				<section class="media-stage">
					<div class="stage-heading">
						<span class="stage-caption"><ImageIcon /> {{ frame.width }} × {{ frame.height }}</span>
						<button type="button" :disabled="busy || loading || previewFailed" @click="resetCamera">
							<RotateClockwiseIcon /> {{ tr('reset-camera') }}
						</button>
					</div>
					<div class="stage-surface">
						<div
							class="media-frame"
							:class="{ 'transparent-frame': background === 'transparent' }"
							:style="frameStyle"
						>
							<canvas ref="canvas" :aria-label="tr('title')" />
							<div v-if="loading || previewFailed" class="stage-overlay" role="status">
								{{ tr(previewFailed ? 'preview-error' : 'loading') }}
							</div>
						</div>
					</div>
					<div class="stage-foot">
						<span>{{ tr('camera-hint') }}</span>
					</div>
				</section>

				<aside class="media-sidebar">
					<fieldset :disabled="busy || loading || previewFailed">
						<legend>{{ tr('pose') }}</legend>
						<div class="pose-grid">
							<button
								v-for="item in POSES"
								:key="item"
								type="button"
								:aria-pressed="pose === item"
								@click="pose = item"
							>
								<svg
									class="pose-icon"
									viewBox="0 0 32 40"
									fill="none"
									stroke="currentColor"
									stroke-width="2.1"
									stroke-linecap="round"
									aria-hidden="true"
								>
									<rect x="11.5" y="2.5" width="9" height="9" rx="1" />
									<path d="M16 12v13" />
									<template v-if="item === 'wave'">
										<path d="M16 16l-8-10M16 16l8 9M16 25l-5 12M16 25l5 12" />
									</template>
									<template v-else-if="item === 'walk'">
										<path d="M16 16L7 22M16 16l9-5M16 25L6 35M16 25l10 12" />
									</template>
									<template v-else-if="item === 'zombie'">
										<path d="M16 16L5 12M16 16l11-4M16 25l-5 12M16 25l5 12" />
									</template>
									<template v-else-if="item === 'hero'">
										<path d="M16 16L6 24M16 16l10 8M16 25L7 37M16 25l9 12" />
									</template>
									<template v-else-if="item === 'sit'">
										<path d="M16 16L8 24M16 16l8 8M16 25l-9 5M16 25l9 5" />
									</template>
									<template v-else>
										<path d="M16 16L9 25M16 16l7 9M16 25l-4 12M16 25l4 12" />
									</template>
								</svg>
								<span>{{ tr(item) }}</span>
							</button>
						</div>
					</fieldset>
					<fieldset :disabled="busy || loading || previewFailed">
						<legend>{{ tr('scene') }}</legend>
						<label class="minor-label">{{ tr('background') }}</label>
						<div class="background-grid">
							<button
								v-for="item in BACKGROUNDS"
								:key="item.id"
								type="button"
								:aria-pressed="background === item.id"
								@click="background = item.id"
							>
								<span
									class="background-swatch"
									:class="{ 'checker-swatch': item.id === 'transparent' }"
									:style="backgroundStyle(item)"
								/>
								<span>{{ tr(item.id) }}</span>
							</button>
						</div>
						<label class="toggle"
							><input v-model="floor" type="checkbox" :disabled="background === 'transparent'" />{{
								tr('floor')
							}}</label
						>
						<label class="select-field">
							<span>{{ tr('lighting') }}</span>
							<select v-model="lighting">
								<option v-for="item in LIGHTING_PRESETS" :key="item" :value="item">
									{{ tr(item) }}
								</option>
							</select>
						</label>
					</fieldset>
					<fieldset :disabled="busy || loading || previewFailed">
						<legend>{{ tr('camera') }}</legend>
						<div class="camera-grid">
							<button
								v-for="item in CAMERA_PRESETS"
								:key="item"
								type="button"
								:aria-pressed="camera === item"
								@click="camera = item"
							>
								{{ tr('camera-' + item) }}
							</button>
						</div>
						<label v-if="name" class="toggle"
							><input v-model="showName" type="checkbox" />{{ tr('show-name') }}</label
						>
					</fieldset>
				</aside>
			</div>
			<footer class="export-panel">
				<div class="export-status">
					<small
						>{{ tr(deterministicEncoding ? 'video-detail' : 'video-detail-approx')
						}}<template v-if="displayVideoFormat"> · {{ displayVideoFormat }}</template></small
					>
					<p v-if="!canRecord" class="media-notice">{{ tr('video-unavailable') }}</p>
					<p v-else-if="background === 'transparent'" class="media-notice">
						{{ tr('video-transparent') }}
					</p>
					<p v-if="error" class="error" role="alert">{{ error }}</p>
					<p v-else-if="message" class="success" role="status">{{ message }}</p>
					<div v-if="status === 'recording'" class="record-progress" role="status">
						<span>{{ tr('recording') }} {{ Math.round(progress * 100) }}%</span>
						<progress :value="progress" max="1" />
						<button type="button" @click="abortRecording?.abort()">{{ tr('cancel') }}</button>
					</div>
				</div>
				<div class="export-actions">
					<button
						type="button"
						:disabled="!canRecord || busy || loading || previewFailed"
						@click="exportVideo"
					>
						<RotateClockwiseIcon /> {{ tr('video') }}
					</button>
					<button
						type="button"
						class="primary"
						:disabled="busy || loading || previewFailed"
						@click="exportImage"
					>
						<DownloadIcon />
						{{ tr(status === 'saving' || status === 'rendering' ? 'saving' : 'render') }} · PNG
					</button>
				</div>
			</footer>
		</dialog>
	</Teleport>
</template>

<style scoped>
.skin-media-studio {
	--media-panel: #111522;
	--media-border: #b985ef2d;
	position: fixed;
	inset: 0;
	margin: auto;
	width: min(94vw, 88rem);
	height: min(92vh, 58rem);
	max-width: none;
	max-height: none;
	padding: 0;
	color: #f1eafb;
	border: 1px solid #b985ef42;
	border-radius: 0.9rem;
	background: #090b13;
	overflow: hidden;
	box-shadow: 0 20px 70px #000b;
	font: inherit;
}
.skin-media-studio[open] {
	display: flex;
	flex-direction: column;
}
.skin-media-studio::backdrop {
	background: #060812c9;
}
.media-header {
	display: flex;
	align-items: center;
	gap: 1rem;
	padding: 0.85rem 1.05rem;
	border-bottom: 1px solid var(--media-border);
	background: var(--media-panel);
}
.media-title {
	flex: 1;
	min-width: 0;
}
.media-title small {
	font-size: 0.64rem;
	color: #c99cf9;
	font-weight: 800;
	letter-spacing: 0.14em;
}
.media-title h2 {
	font-size: 1.35rem;
	margin: 0.12rem 0 0;
	line-height: 1.25;
	font-weight: 750;
	color: #f5effe;
}
.frame-picker,
.select-field {
	display: grid;
	gap: 0.34rem;
	font-size: 0.74rem;
	color: #bdb1d1;
}
button,
select {
	font: inherit;
	color: #eee8f8;
	border: 1px solid var(--media-border);
	background: #1a2030;
	border-radius: 0.48rem;
}
select {
	padding: 0.5rem;
	min-width: 0;
}
button {
	display: inline-flex;
	align-items: center;
	justify-content: center;
	gap: 0.4rem;
	padding: 0.46rem 0.65rem;
	min-height: 2.2rem;
	cursor: pointer;
	font-size: 0.81rem;
}
button:hover:not(:disabled) {
	background: #2c2142;
}
button[aria-pressed='true'] {
	background: #7535d53d;
	border-color: #b775f0;
}
button.primary {
	background: #8b36e0;
	border-color: #b775f0;
	font-weight: 700;
}
button.primary:hover:not(:disabled) {
	background: #a25cf2;
}
button:disabled,
fieldset:disabled {
	opacity: 0.45;
	cursor: default;
}
button svg {
	width: 1rem;
	height: 1rem;
	flex: none;
}
button:focus-visible,
select:focus-visible,
input:focus-visible {
	outline: 2px solid #d8b4fe;
	outline-offset: 2px;
}
.close-button {
	padding: 0.5rem;
	min-width: 2.2rem;
}
.media-workspace {
	flex: 1;
	min-height: 0;
	display: grid;
	grid-template-columns: minmax(0, 1fr) clamp(17rem, 26vw, 22rem);
}
.media-stage {
	min-height: 0;
	min-width: 0;
	display: flex;
	flex-direction: column;
	background: radial-gradient(ellipse at 50% 34%, #211630, #090c15 68%);
}
.stage-heading,
.stage-foot {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 0.6rem;
	padding: 0.6rem 0.85rem;
	font-size: 0.74rem;
	color: #c8bad9;
}
.stage-caption {
	font-variant-numeric: tabular-nums;
	display: flex;
	align-items: center;
	gap: 0.4rem;
}
.stage-caption svg {
	width: 1rem;
	height: 1rem;
	color: #c084fc;
}
.stage-surface {
	flex: 1;
	min-height: 0;
	display: grid;
	place-items: center;
	padding: 0.75rem;
	/* Both width and height constrain a landscape/portrait frame. */
	container-type: size;
}
.media-frame {
	position: relative;
	width: min(100cqw, calc(100cqh * var(--frame-ratio)));
	height: auto;
	max-width: 100%;
	max-height: 100%;
	aspect-ratio: var(--frame-ratio);
	background: #0e1020;
	box-shadow:
		0 0 0 1px #d8b4fe38,
		0 12px 40px #0007;
	overflow: hidden;
	border-radius: 0.36rem;
}
.media-frame canvas {
	width: 100%;
	height: 100%;
	display: block;
	touch-action: none;
	cursor: grab;
}
.media-frame canvas:active {
	cursor: grabbing;
}
.transparent-frame,
.checker-swatch {
	background: repeating-conic-gradient(#2c2d3b 0 25%, #171a28 0 50%) 50% / 16px 16px;
}
.stage-overlay {
	position: absolute;
	inset: 0;
	display: grid;
	place-items: center;
	text-align: center;
	padding: 1rem;
	background: #090b13ad;
}
.stage-foot {
	flex-wrap: wrap;
	border-top: 1px solid var(--media-border);
	min-height: 2.9rem;
}
.record-progress {
	display: flex;
	align-items: center;
	gap: 0.55rem;
	flex-wrap: wrap;
}
progress {
	accent-color: #b775f0;
	width: 5rem;
}
.media-sidebar {
	min-height: 0;
	overflow-y: auto;
	background: var(--media-panel);
	border-left: 1px solid var(--media-border);
	padding: 0.95rem;
	display: flex;
	flex-direction: column;
	gap: 1.1rem;
	scrollbar-color: #604287 #111522;
}
fieldset {
	padding: 0;
	margin: 0;
	border: 0;
	min-width: 0;
	display: grid;
	gap: 0.65rem;
}
legend {
	margin-bottom: 0.65rem;
	padding: 0;
	font-size: 0.73rem;
	font-weight: 750;
	letter-spacing: 0.11em;
	text-transform: uppercase;
	color: #cfadf6;
}
.pose-grid,
.background-grid {
	display: grid;
	grid-template-columns: repeat(3, minmax(0, 1fr));
	gap: 0.42rem;
}
.pose-grid button,
.background-grid button {
	min-width: 0;
	flex-direction: column;
	justify-content: flex-start;
	padding: 0.45rem 0.2rem;
	font-size: 0.68rem;
	overflow-wrap: anywhere;
}
.pose-grid .pose-icon {
	width: 2rem;
	height: 2.45rem;
	color: #d3b7f7;
}
.background-swatch {
	display: block;
	width: calc(100% - 0.15rem);
	height: 1.65rem;
	border-radius: 0.24rem;
	border: 1px solid #ffffff16;
}
.minor-label,
.toggle {
	font-size: 0.76rem;
	color: #d3c7e5;
}
.toggle {
	display: flex;
	align-items: center;
	gap: 0.55rem;
}
.toggle input {
	accent-color: #8b36e0;
	flex: none;
}
.camera-grid {
	display: grid;
	grid-template-columns: repeat(2, minmax(0, 1fr));
	gap: 0.4rem;
}
.camera-grid button {
	overflow-wrap: anywhere;
	min-width: 0;
}
.export-panel {
	display: flex;
	flex-shrink: 0;
	align-items: center;
	gap: 0.75rem;
	padding: 0.7rem 0.95rem;
	border-top: 1px solid var(--media-border);
	background: var(--media-panel);
}
.export-status {
	display: grid;
	gap: 0.3rem;
	flex: 1;
	min-width: 0;
}
.export-actions {
	display: flex;
	flex-wrap: wrap;
	gap: 0.5rem;
}
.export-panel button {
	justify-content: center;
	min-height: 2.65rem;
}
.export-panel small,
.media-notice {
	font-size: 0.7rem;
	color: #bdb1d1;
	margin: 0;
}
.error,
.success {
	font-size: 0.77rem;
	margin: 0.25rem 0 0;
	color: #fb9aaa;
	overflow-wrap: anywhere;
}
.success {
	color: #91dabb;
}
@media (max-width: 800px) {
	.skin-media-studio {
		width: 97vw;
		height: 95vh;
	}
	.media-header {
		gap: 0.5rem;
		flex-wrap: wrap;
	}
	.media-title {
		min-width: 10rem;
	}
	.media-workspace {
		display: flex;
		flex-direction: column;
		overflow-y: auto;
	}
	.export-panel {
		flex-direction: column;
		align-items: stretch;
		gap: 0.35rem;
		padding: 0.5rem 0.8rem;
	}
	.export-actions {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
	}
	.export-panel button {
		min-height: 2.35rem;
	}
	.media-stage {
		min-height: min(50vh, 30rem);
		flex: 0 0 min(50vh, 30rem);
	}
	.media-sidebar {
		overflow-y: visible;
		border-left: none;
		border-top: 1px solid var(--media-border);
		flex: none;
	}
	.pose-grid,
	.background-grid {
		grid-template-columns: repeat(auto-fit, minmax(5rem, 1fr));
	}
}
@supports not (width: 1cqw) {
	.media-frame {
		width: 100%;
		height: 100%;
		aspect-ratio: auto;
	}
	.media-frame canvas {
		object-fit: contain;
	}
}
</style>
