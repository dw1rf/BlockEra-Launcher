<script setup lang="ts">
import { CheckIcon, DropdownIcon, FilterIcon, ImageIcon, SearchIcon, XIcon } from '@modrinth/assets'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DressCategory } from '@/helpers/skin-dress'

import {
	canRemixMosaicary,
	listMosaicary,
	MOSAICARY_CATEGORIES,
	MOSAICARY_CREDIT,
	MOSAICARY_SORTS,
	MosaicaryRateLimit,
	type MosaicaryQuery,
	type MosaicarySkin,
} from '@/helpers/mosaicary-catalog'

defineProps<{ busy: boolean; selectedId?: string; part: DressCategory }>()
const emit = defineEmits<{ select: [skin: MosaicarySkin]; fallback: [] }>()
const { t, locale } = useI18n()
const tr = (key: string) => t('blockera.skin-studio.' + key)
const q = ref('')
const searchInput = ref<HTMLInputElement>()
function clearSearch() {
	q.value = ''
	searchInput.value?.focus()
}
const arms = ref<MosaicaryQuery['arms']>('')
const category = ref<MosaicaryQuery['category']>('')
const sort = ref<MosaicaryQuery['sort']>('popular')
const source = ref<MosaicaryQuery['source']>('all')
const filtersOpen = ref(false)
const sortOpen = ref(false)
const sortWrap = ref<HTMLElement>()
const sortTrigger = ref<HTMLButtonElement>()
const filterCount = computed(() => Number(!!arms.value) + Number(!!category.value) + Number(source.value !== 'all'))
const formattedTotal = computed(() => new Intl.NumberFormat(locale.value).format(total.value))
function resetFilters() {
	arms.value = ''
	category.value = ''
	source.value = 'all'
}
async function toggleSort() {
	sortOpen.value = !sortOpen.value
	if (sortOpen.value) {
		await nextTick()
		sortWrap.value?.querySelector<HTMLButtonElement>('[aria-checked="true"]')?.focus()
	}
}
function closeSort(focus = false) {
	sortOpen.value = false
	if (focus) sortTrigger.value?.focus()
}
function chooseSort(value: MosaicaryQuery['sort']) {
	sort.value = value
	closeSort(true)
}
function sortKeys(event: KeyboardEvent) {
	if (event.key === 'Escape') {
		event.preventDefault()
		closeSort(true)
		return
	}
	if (!sortOpen.value || !['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return
	event.preventDefault()
	const buttons = [...(sortWrap.value?.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]') ?? [])]
	const current = buttons.findIndex((button) => button === document.activeElement)
	const index = event.key === 'Home' ? 0 : event.key === 'End' ? buttons.length - 1 : (current + (event.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length
	buttons[index]?.focus()
}
function outsideSort(event: PointerEvent) {
	if (sortOpen.value && event.target instanceof Node && !sortWrap.value?.contains(event.target)) closeSort()
}
onMounted(() => document.addEventListener('pointerdown', outsideSort))
onBeforeUnmount(() => document.removeEventListener('pointerdown', outsideSort))

const items = shallowRef<MosaicarySkin[]>([])
const failedImages = ref(new Set<string>())
function markImageFailed(id: string) { failedImages.value.add(id) }
const total = ref(0)
const nextPage = ref(1)
const more = ref(false)
const loading = ref(false)
const error = ref('')
let timer: ReturnType<typeof setTimeout> | undefined
let generation = 0
let controller: AbortController | undefined
let limitedUntil = 0

async function load(reset = false, token = generation) {
	if (loading.value || token !== generation) return
	if (Date.now() < limitedUntil) {
		error.value = tr('mosaicary-rate-limit')
		return
	}
	loading.value = true
	error.value = ''
	controller?.abort()
	const request = new AbortController()
	controller = request
	try {
		const response = await listMosaicary(
			{
				q: q.value,
				arms: arms.value,
				category: category.value,
				sort: sort.value,
				source: source.value,
				page: reset ? 1 : nextPage.value,
			},
			request.signal,
		)
		if (token !== generation || request.signal.aborted) return
		const seen = new Set(reset ? [] : items.value.map((item) => item.id))
		items.value = [
			...(reset ? [] : items.value),
			...response.items.filter((item) => !seen.has(item.id)),
		]
		total.value = response.total
		more.value = response.hasMore
		nextPage.value = response.page + 1
	} catch (e) {
		if (token !== generation || request.signal.aborted) return
		if (e instanceof MosaicaryRateLimit) {
			limitedUntil = Date.now() + e.retryAfter * 1000
			error.value = tr('mosaicary-rate-limit')
		} else error.value = tr('mosaicary-error')
	} finally {
		if (token === generation) loading.value = false
	}
}
function schedule() {
	const token = ++generation
	controller?.abort()
	clearTimeout(timer)
	loading.value = false
	error.value = ''
	items.value = []
	failedImages.value.clear()
	total.value = 0
	more.value = false
	nextPage.value = 1
	timer = setTimeout(() => void load(true, token), 300)
}
watch([q, arms, category, sort, source], schedule, { immediate: true })
onBeforeUnmount(() => {
	generation++
	controller?.abort()
	clearTimeout(timer)
})
function author(skin: MosaicarySkin) {
	return skin.by ?? ''
}
function openCatalogue() {
	void openUrl(MOSAICARY_CREDIT).catch(() => {})
}
</script>

<template>
	<div class="mosaicary-catalog">
		<div class="remote-toolbar">
			<div class="remote-search-row">
				<label class="remote-search">
					<SearchIcon aria-hidden="true" />
					<input ref="searchInput" v-model="q" class="remote-query" maxlength="120" type="search" :placeholder="tr('dress-catalog-search')" :aria-label="tr('dress-catalog-search')" />
					<button v-if="q" type="button" class="search-clear" :aria-label="t('blockera.localized.ru.a736131fb81e')" :title="t('blockera.localized.ru.a736131fb81e')" @click="clearSearch"><XIcon /></button>
				</label>
				<button type="button" class="filter-toggle" :aria-label="t('blockera.localized.ru.67e16da29928')" :class="{ active: filtersOpen || filterCount }" :aria-expanded="filtersOpen" aria-controls="mosaicary-filters" @click="filtersOpen = !filtersOpen">
					<FilterIcon />
					<span>{{ t('blockera.localized.ru.67e16da29928') }}</span>
					<span v-if="filterCount" class="filter-count">{{ filterCount }}</span>
				</button>
			</div>
			<div class="remote-summary-row">
				<div class="remote-meta">
					<span v-if="total" class="remote-total">{{ t('blockera.skin-studio.dress-catalog-count', { count: formattedTotal }) }}</span>
					<button class="credit" type="button" @click="openCatalogue">{{ tr('mosaicary-credit') }} ↗</button>
				</div>
				<div ref="sortWrap" class="sort-wrap" @keydown="sortKeys">
					<button ref="sortTrigger" type="button" class="sort-trigger" :aria-label="tr('mosaicary-sort') + ': ' + tr('mosaicary-sort-' + sort)" aria-haspopup="menu" :aria-expanded="sortOpen" @click="toggleSort">
						<span>{{ tr('mosaicary-sort-' + sort) }}</span>
						<DropdownIcon :class="{ rotated: sortOpen }" />
					</button>
					<div v-if="sortOpen" class="sort-menu" role="menu" :aria-label="tr('mosaicary-sort')">
						<button v-for="item in MOSAICARY_SORTS" :key="item" type="button" role="menuitemradio" :aria-checked="sort === item" @click="chooseSort(item)">
							<span>{{ tr('mosaicary-sort-' + item) }}</span><CheckIcon v-if="sort === item" />
						</button>
					</div>
				</div>
			</div>
			<section v-if="filtersOpen" id="mosaicary-filters" class="filter-panel" :aria-label="t('blockera.localized.ru.67e16da29928')">
				<div class="filter-panel-heading">
					<strong>{{ t('blockera.localized.ru.67e16da29928') }}</strong>
					<button v-if="filterCount" type="button" class="filter-reset" @click="resetFilters">
						{{ t('blockera.localized.ru.03ead01c5b2d') }}
					</button>
				</div>
				<div class="filter-group" role="group" :aria-label="tr('model')">
					<span>{{ tr('model') }}</span>
					<div class="filter-choices">
						<button v-for="item in ['','classic','slim'] as const" :key="item" type="button" :aria-pressed="arms === item" @click="arms = item">{{ item ? tr(item) : tr('mosaicary-model-all') }}</button>
					</div>
				</div>
				<div class="filter-group" role="group" :aria-label="tr('mosaicary-category')">
					<span>{{ tr('mosaicary-category') }}</span>
					<div class="filter-choices">
						<button type="button" :aria-pressed="category === ''" @click="category = ''">{{ tr('mosaicary-category-all') }}</button>
						<button v-for="item in MOSAICARY_CATEGORIES" :key="item" type="button" :aria-pressed="category === item" @click="category = item">{{ tr('mosaicary-category-' + item) }}</button>
					</div>
				</div>
				<div class="filter-group" role="group" :aria-label="tr('dress-source')">
					<span>{{ tr('dress-source') }}</span>
					<div class="filter-choices">
						<button v-for="item in ['all','published','found'] as const" :key="item" type="button" :aria-pressed="source === item" @click="source = item">{{ tr('mosaicary-source-' + item) }}</button>
					</div>
				</div>
			</section>
		</div>
		<p v-if="error" class="remote-error" role="alert">
			{{ error }}
			<button type="button" @click="load(!items.length)">{{ tr('dress-catalog-retry') }}</button>
			<button type="button" @click="emit('fallback')">{{ tr('mosaicary-fallback') }}</button>
		</p>
		<p v-else-if="loading && !items.length" class="remote-hint" role="status">
			{{ tr('dress-loading') }}
		</p>
		<p v-else-if="!items.length && !more" class="remote-hint">{{ tr('dress-catalog-empty') }}</p>
		<div class="remote-grid">
			<button
				v-for="skin in items"
				:key="skin.id"
				type="button"
				class="remote-card"
				:title="skin.name"
				:disabled="busy"
				:aria-pressed="selectedId === skin.id"
				@click="emit('select', skin)"
			>
				<span class="remote-picture" :data-part="part">
					<ImageIcon v-if="failedImages.has(skin.id)" class="remote-image-fallback" aria-hidden="true" />
					<img
						v-else
						@error="markImageFailed(skin.id)"
						:src="skin.picture"
						alt=""
						referrerpolicy="no-referrer"
						crossorigin="anonymous"
						loading="lazy"
						decoding="async"
					/>
				</span>
				<span class="remote-name">{{ skin.name }}</span>
				<small v-if="author(skin)" class="remote-by">{{ author(skin) }}</small>
				<small class="remote-license">{{
					canRemixMosaicary(skin) ? skin.license?.toUpperCase() : tr('mosaicary-whole-only')
				}}</small>
			</button>
		</div>
		<button v-if="more" class="remote-more" type="button" :disabled="loading" @click="load()">
			{{ loading ? tr('dress-loading') : tr('dress-catalog-more') }}
		</button>
	</div>
</template>

<style scoped>
.mosaicary-catalog {
	display: grid;
	gap: 0.6rem;
	min-width: 0;
}
.remote-toolbar {
	display: grid;
	gap: 0.65rem;
	min-width: 0;
}
.remote-search-row, .remote-summary-row {
	display: flex;
	align-items: center;
	gap: 0.55rem;
	min-width: 0;
}
.remote-search {
	flex: 1;
	min-width: 0;
	height: 2.65rem;
	display: flex;
	align-items: center;
	gap: 0.6rem;
	padding: 0 0.75rem;
	background: #181d2b;
	border: 1px solid #343a50;
	border-radius: 0.55rem;
	color: #a7aec1;
	transition: border-color .16s;
}
.remote-search:focus-within {
	border-color: #b282f2;
	box-shadow: 0 0 0 2px #a855f72a;
}
.remote-search svg {
	width: 1.05rem;
	height: 1.05rem;
	flex: none;
}
.remote-search input.remote-query {
	appearance: none;
	min-width: 0;
	width: 100%;
	height: 100%;
	padding: 0;
	margin: 0;
	background: transparent;
	border: 0 !important;
	outline: 0 !important;
	box-shadow: none !important;
	color: #f1edf9;
	font: inherit;
	font-size: 0.84rem;
}
.remote-search input::-webkit-search-cancel-button { display: none; }
.remote-query::placeholder { color: #97a0b5; opacity: 1; }
.search-clear {
	width: 1.65rem;
	height: 1.65rem;
	flex: none;
	display: grid;
	place-items: center;
	background: transparent;
	border: 0;
	border-radius: .35rem;
	color: #aeb7c9;
	cursor: pointer;
}
.search-clear:hover { background: #2a3244; }
.filter-toggle, .sort-trigger {
	display: inline-flex;
	align-items: center;
	justify-content: center;
	gap: .4rem;
	flex: none;
	height: 2.65rem;
	padding: 0 .75rem;
	background: #191f2c;
	color: #e2e4ef;
	border: 1px solid #343a50;
	border-radius: .55rem;
	font-size: .79rem;
	font-weight: 580;
	cursor: pointer;
}
.filter-toggle:hover, .sort-trigger:hover { background: #252b3b; }
.filter-toggle svg, .sort-trigger svg { width: 1rem; height: 1rem; flex: none; }
.filter-toggle.active { background: #29213e; color: #e0c3ff; border-color: #8156b2; }
.filter-count { font-size: .72rem; color: #f0dcff; font-variant-numeric: tabular-nums; }
.remote-summary-row { justify-content: space-between; flex-wrap: wrap; }
.remote-meta { display: flex; flex: 1 1 10rem; align-items: baseline; flex-wrap: wrap; gap: .45rem .7rem; min-width: 0; }
.remote-total { color: #c1c7d7; font-size: .77rem; font-variant-numeric: tabular-nums; }
.credit {
	color: #c2aafa;
	background: transparent;
	padding: 0;
	border: 0;
	text-decoration: underline;
	text-underline-offset: 3px;
	font-size: .72rem;
	cursor: pointer;
}
.sort-wrap { position: relative; flex: none; }
.sort-trigger { height: 2rem; padding: 0 .6rem; }
.sort-trigger svg { transition: transform .16s; }
.sort-trigger svg.rotated { transform: rotate(180deg); }
.sort-menu {
	position: absolute;
	z-index: 20;
	right: 0;
	top: calc(100% + .35rem);
	min-width: 10rem;
	display: grid;
	padding: .3rem;
	background: #1d2332;
	border: 1px solid #4b4660;
	border-radius: .55rem;
	box-shadow: 0 12px 25px #0007;
}
.sort-menu button {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: .4rem;
	border: 0;
	background: transparent;
	color: #e6e2f0;
	font-size: .8rem;
	text-align: left;
	padding: .5rem;
	border-radius: .35rem;
	cursor: pointer;
}
.sort-menu button:hover, .sort-menu button[aria-checked='true'] { background: #352749; }
.sort-menu button svg { width: .9rem; height: .9rem; color: #d3b5ff; }
.filter-panel {
	display: grid;
	gap: .65rem;
	padding: .8rem;
	background: #161b29;
	border: 1px solid #353d51;
	border-radius: .6rem;
}
.filter-panel-heading { display: flex; align-items: center; justify-content: space-between; gap: .5rem; }
.filter-panel-heading strong { color: #eee9f7; font-size: .84rem; }
.filter-reset {
	background: transparent;
	border: 0;
	color: #c2aafa;
	font-size: .73rem;
	padding: .2rem;
	cursor: pointer;
}
.filter-group { display: grid; gap: .36rem; }
.filter-group > span { color: #aeb7c9; font-size: .73rem; font-weight: 550; }
.filter-choices { display: flex; align-items: center; gap: .35rem; flex-wrap: wrap; }
.filter-choices button {
	padding: .42rem .68rem;
	border-radius: .35rem;
	border: 1px solid #384055;
	background: #202636;
	color: #d9deea;
	font-size: .77rem;
	cursor: pointer;
}
.filter-choices button:hover { border-color: #9c7bc8; }
.filter-choices button[aria-pressed='true'] {
	background: #392653;
	border-color: #8760c4;
	color: #e9d8ff;
}
.remote-toolbar button:focus-visible {
	outline: 2px solid #c9a1f9;
	outline-offset: 2px;
}
.remote-more, .remote-error button {
	border: 1px solid #474052;
	border-radius: 0.4rem;
	background: #222638;
	padding: 0.38rem 0.55rem;
	color: #eee;
	font-size: 0.72rem;
}
@media (max-width: 500px) { .filter-toggle { padding-inline: .5rem; } .filter-toggle span:not(.filter-count) { display:none; } .filter-toggle { min-width: 2.65rem; } }
@media (prefers-reduced-motion: reduce) { .remote-search, .sort-trigger svg { transition: none; } }
.remote-hint,
.remote-error {
	color: #aaa8bb;
	font-size: 0.74rem;
	margin: 0;
}
.remote-error {
	color: #f6b6ac;
	display: flex;
	flex-wrap: wrap;
	align-items: center;
	gap: 0.3rem;
}
.remote-grid {
	display: grid;
	grid-template-columns: repeat(auto-fill, minmax(min(112px, 100%), 1fr));
	gap: 0.4rem;
	max-height: clamp(20rem, 47vh, 32rem);
	overflow-y: auto;
	grid-auto-rows: minmax(172px, auto);
}
.remote-card {
	min-width: 0;
	display: grid;
	justify-items: center;
	align-content: start;
	text-align: center;
	gap: 0.2rem;
	background: #181d2b;
	border: 1px solid #363547;
	border-radius: 0.55rem;
	padding: 0.35rem;
	height: auto;
	min-height: 172px;
	grid-template-rows: 112px auto auto auto;
	align-self: start;
}
.remote-card:hover,
.remote-card[aria-pressed='true'] {
	border-color: #c49bff;
	background: #27233a;
}
.remote-card:disabled {
	opacity: 0.65;
}
.remote-picture {
	display: block;
	width: 100%;
	height: 112px;
	overflow: hidden;
	border-radius: 0.3rem;
}
.remote-image-fallback { width: 1.8rem; height: 1.8rem; color: #7e899e; margin-top: 40px; }
.remote-picture[data-part='head'] img {
	transform: scale(1.7);
	transform-origin: 50% 0%;
}
.remote-picture[data-part='top'] img {
	transform: scale(1.27);
	transform-origin: 50% 42%;
}
.remote-picture[data-part='pants'] img {
	transform: scale(1.5);
	transform-origin: 50% 77%;
}
.remote-picture[data-part='shoes'] img {
	transform: scale(1.8);
	transform-origin: 50% 100%;
}
.remote-card img {
	width: min(100%, 124px);
	height: 112px;
	object-fit: contain;
}
.remote-name {
	font-size: 0.72rem;
	color: #f2effa;
	width: 100%;
	white-space: nowrap;
	overflow: hidden;
	text-overflow: ellipsis;
}
.remote-by,
.remote-license {
	font-size: 0.62rem;
	color: #aaa8bc;
	width: 100%;
	white-space: nowrap;
	overflow: hidden;
	text-overflow: ellipsis;
}
.remote-license {
	color: #bda4ef;
}
.remote-more {
	justify-self: stretch;
}
</style>
