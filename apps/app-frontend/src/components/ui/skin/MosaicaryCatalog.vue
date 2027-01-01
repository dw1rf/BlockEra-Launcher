<script setup lang="ts">
import { SearchIcon } from '@modrinth/assets'
import { openUrl } from '@tauri-apps/plugin-opener'
import { onBeforeUnmount, ref, shallowRef, watch } from 'vue'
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
const { t } = useI18n()
const tr = (key: string) => t('blockera.skin-studio.' + key)
const q = ref('')
const arms = ref<MosaicaryQuery['arms']>('')
const category = ref<MosaicaryQuery['category']>('')
const sort = ref<MosaicaryQuery['sort']>('popular')
const source = ref<MosaicaryQuery['source']>('all')
const items = shallowRef<MosaicarySkin[]>([])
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
		<div class="mosaicary-top">
			<button class="credit" type="button" @click="openCatalogue">
				{{ tr('mosaicary-credit') }} ↗
			</button>
		</div>
		<label class="remote-search">
			<SearchIcon aria-hidden="true" />
			<input
				v-model="q"
				maxlength="120"
				type="search"
				:placeholder="tr('dress-catalog-search')"
				:aria-label="tr('dress-catalog-search')"
			/>
		</label>
		<div class="remote-filters">
			<select v-model="arms" :aria-label="tr('dress-donor-model')">
				<option value="">{{ tr('mosaicary-model-all') }}</option>
				<option value="classic">{{ tr('classic') }}</option>
				<option value="slim">{{ tr('slim') }}</option>
			</select>
			<select v-model="category" :aria-label="tr('mosaicary-category')">
				<option value="">{{ tr('mosaicary-category') }}</option>
				<option v-for="item in MOSAICARY_CATEGORIES" :key="item" :value="item">
					{{ tr('mosaicary-category-' + item) }}
				</option>
			</select>
			<select v-model="sort" :aria-label="tr('mosaicary-sort')">
				<option v-for="item in MOSAICARY_SORTS" :key="item" :value="item">
					{{ tr('mosaicary-sort-' + item) }}
				</option>
			</select>
			<select v-model="source" :aria-label="tr('dress-source')">
				<option value="all">{{ tr('mosaicary-source-all') }}</option>
				<option value="published">{{ tr('mosaicary-source-published') }}</option>
				<option value="found">{{ tr('mosaicary-source-found') }}</option>
			</select>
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
		<p v-if="total" class="remote-hint">
			{{ t('blockera.skin-studio.dress-catalog-count', { count: total }) }}
		</p>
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
					<img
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
.mosaicary-top {
	display: flex;
	flex-wrap: wrap;
	align-items: center;
	justify-content: space-between;
	gap: 0.4rem;
}
.credit {
	color: #b6a5ff;
	background: transparent;
	padding: 0;
	text-align: left;
	font-size: 0.73rem;
	border: 0;
	text-decoration: underline;
	text-underline-offset: 3px;
}
.fallback,
.remote-more,
.remote-error button {
	border: 1px solid #474052;
	border-radius: 0.4rem;
	background: #222638;
	padding: 0.38rem 0.55rem;
	color: #eee;
	font-size: 0.72rem;
}
.remote-search {
	display: flex;
	align-items: center;
	gap: 0.4rem;
	color: #b3b0c1;
	background: #1b1e2b;
	border: 1px solid #363547;
	border-radius: 0.4rem;
	padding: 0.45rem;
}
.remote-search svg {
	width: 1rem;
	height: 1rem;
	flex: none;
}
.remote-search input {
	min-width: 0;
	width: 100%;
	background: transparent;
	color: #fff;
	outline: none;
}
.remote-filters {
	display: grid;
	grid-template-columns: repeat(2, minmax(0, 1fr));
	gap: 0.35rem;
}
.remote-filters select {
	min-width: 0;
	width: 100%;
	background: #1d2130;
	color: #e7e4f0;
	border: 1px solid #363547;
	border-radius: 0.4rem;
	padding: 0.4rem;
	font-size: 0.72rem;
}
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
	min-height: 120px;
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
	height: 124px;
	overflow: hidden;
	border-radius: 0.3rem;
}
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
	height: 124px;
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
