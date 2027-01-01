<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import { computed, onMounted, ref } from 'vue'

type CleanupItem = {
	id: string
	kind: 'backup' | 'cache'
	name: string
	profile_name: string | null
	relative_path: string
	bytes: number
}
type Usage = {
	preview_id: string
	profiles: { path: string; name: string; bytes: number; backup_bytes: number }[]
	cache_bytes: number
	candidates: CleanupItem[]
	warnings: string[]
}
type CleanupResult = { removed_count: number; removed_bytes: number; failures: string[] }

const usage = ref<Usage | null>(null)
const loading = ref(false)
const cleaning = ref(false)
const error = ref('')
const selected = ref<string[]>([])
const reviewing = ref(false)
const result = ref<CleanupResult | null>(null)
const kind = ref('all')
const search = ref('')
const visibleCount = ref(100)
const selectedFiles = computed(
	() => usage.value?.candidates.filter((file) => selected.value.includes(file.id)) ?? [],
)
const selectedBytes = computed(() => selectedFiles.value.reduce((sum, file) => sum + file.bytes, 0))
const profileBytes = computed(
	() => usage.value?.profiles.reduce((sum, profile) => sum + profile.bytes, 0) ?? 0,
)
const backupBytes = computed(
	() => usage.value?.profiles.reduce((sum, profile) => sum + profile.backup_bytes, 0) ?? 0,
)
const filteredFiles = computed(() => {
	const query = search.value.trim().toLocaleLowerCase()
	return (
		usage.value?.candidates.filter(
			(file) =>
				(kind.value === 'all' || file.kind === kind.value) &&
				`${file.profile_name ?? ''} ${file.name}`.toLocaleLowerCase().includes(query),
		) ?? []
	)
})

function size(bytes: number) {
	if (bytes < 1024) return `${bytes} Б`
	const units = ['КиБ', 'МиБ', 'ГиБ', 'ТиБ']
	let value = bytes / 1024
	let unit = 0
	while (value >= 1024 && unit < units.length - 1) {
		value /= 1024
		unit++
	}
	return `${new Intl.NumberFormat('ru-RU', { maximumFractionDigits: 1 }).format(value)} ${units[unit]}`
}

function message(cause: unknown) {
	return cause && typeof cause === 'object' && 'message' in cause
		? String(cause.message)
		: String(cause)
}

async function scan() {
	if (loading.value || cleaning.value) return
	loading.value = true
	result.value = null
	error.value = ''
	reviewing.value = false
	selected.value = []
	try {
		usage.value = await invoke<Usage>('plugin:storage|storage_scan')
	} catch (cause) {
		usage.value = null
		error.value = message(cause)
	} finally {
		loading.value = false
	}
}

async function cleanup() {
	if (!usage.value || !reviewing.value || !selectedFiles.value.length || cleaning.value) return
	cleaning.value = true
	error.value = ''
	try {
		result.value = await invoke<CleanupResult>('plugin:storage|storage_cleanup', {
			previewId: usage.value.preview_id,
			selectedIds: [...selected.value],
		})
	} catch (cause) {
		error.value = message(cause)
	} finally {
		cleaning.value = false
		reviewing.value = false
		selected.value = []
		// The backend consumes a preview on cleanup, including partial failures.
		usage.value = null
	}
}

onMounted(() => void scan())
</script>

<template>
	<section class="settings-section storage-panel" aria-labelledby="storage-usage-title">
		<div class="settings-section-heading">
			<div>
				<h3 id="storage-usage-title">{{ $t('blockera.localized.ru.f86379c49188') }}</h3>
				<p>{{ $t('blockera.localized.ru.d4ef4c8b135f') }}</p>
			</div>
			<button class="btn" :disabled="loading || cleaning || reviewing" @click="scan">
				{{
					loading
						? $t('blockera.localized.ru.a63ffdab59cc')
						: $t('blockera.localized.ru.9d9122f89fbc')
				}}
			</button>
		</div>
		<p v-if="loading" role="status">
			{{ $t('blockera.localized.ru.8d1f71c47017') }}
		</p>
		<p v-if="error" class="text-red" role="alert">{{ error }}</p>
		<div v-if="result" class="storage-result" role="status">
			<p>
				{{
					$t('blockera.dynamic.6c789ef79223', {
						count: result.removed_count,
						size: size(result.removed_bytes),
					})
				}}
			</p>
			<ul v-if="result.failures.length">
				<li v-for="failure in result.failures" :key="failure">{{ failure }}</li>
			</ul>
			<p>{{ $t('blockera.localized.ru.968715868efd') }}</p>
		</div>
		<template v-if="usage">
			<div class="storage-totals">
				<div>
					<span>{{ $t('blockera.localized.ru.d2d81d01d8af') }}</span
					><strong>{{ size(profileBytes) }}</strong>
				</div>
				<div>
					<span>{{ $t('blockera.ui.530cc25bdc7d') }}</span
					><strong>{{ size(backupBytes) }}</strong>
				</div>
				<div>
					<span>{{ $t('blockera.localized.ru.2722c3b31f9d') }}</span
					><strong>{{ size(usage.cache_bytes) }}</strong>
				</div>
			</div>
			<p class="storage-note">
				{{ $t('blockera.localized.ru.ad4a914392e7') }}
			</p>
			<div v-if="usage.profiles.length" class="storage-table-scroll">
				<table>
					<caption class="sr-only">
						{{
							$t('blockera.localized.ru.a020ac9867c6')
						}}
					</caption>
					<thead>
						<tr>
							<th scope="col">{{ $t('blockera.localized.ru.930d472538c7') }}</th>
							<th scope="col">{{ $t('blockera.ui.6ce6c512ea43') }}</th>
							<th scope="col">{{ $t('blockera.localized.ru.fa5b3aeac4a1') }}</th>
						</tr>
					</thead>
					<tbody>
						<tr v-for="profile in usage.profiles" :key="profile.path">
							<th scope="row">{{ profile.name }}</th>
							<td>{{ size(profile.bytes) }}</td>
							<td>{{ size(profile.backup_bytes) }}</td>
						</tr>
					</tbody>
				</table>
			</div>
			<details v-if="usage.warnings.length" class="storage-warnings">
				<summary>
					{{ $t('blockera.dynamic.73f2ae7215e2', { count: usage.warnings.length }) }}
				</summary>
				<ul>
					<li v-for="(warning, index) in usage.warnings" :key="index">{{ warning }}</li>
				</ul>
			</details>
			<div class="storage-cleanup">
				<h4>
					{{
						reviewing
							? $t('blockera.localized.ru.e3aecff036f3')
							: $t('blockera.localized.ru.753ad3cd0b24')
					}}
				</h4>
				<p>
					{{ $t('blockera.localized.ru.241642b30c55') }}
				</p>
				<template v-if="reviewing">
					<p class="storage-danger">
						{{
							$t('blockera.dynamic.af459aa3be99', {
								count: selectedFiles.length,
								size: size(selectedBytes),
							})
						}}
					</p>
					<ul class="storage-review">
						<li v-for="file in selectedFiles" :key="file.id">
							<span>{{ file.relative_path }}</span
							><strong>{{ size(file.bytes) }}</strong>
						</li>
					</ul>
					<div class="storage-actions">
						<button class="btn" :disabled="cleaning" @click="reviewing = false">
							{{ $t('blockera.localized.ru.f350a84a65d4') }}
						</button>
						<button class="btn storage-delete" :disabled="cleaning" @click="cleanup">
							{{
								cleaning
									? $t('blockera.localized.ru.67e06490d593')
									: $t('blockera.localized.ru.e0971a72b3a5')
							}}
						</button>
					</div>
				</template>
				<template v-else>
					<div v-if="usage.candidates.length" class="storage-filters">
						<input
							v-model="search"
							class="input"
							type="search"
							:aria-label="$t('blockera.localized.ru.52bbbff9bdad')"
							:placeholder="$t('blockera.localized.ru.61bd0a903a91')"
						/>
						<select v-model="kind" :aria-label="$t('blockera.localized.ru.06dc79211ef0')">
							<option value="all">{{ $t('blockera.localized.ru.03940f356026') }}</option>
							<option value="backup">{{ $t('blockera.ui.530cc25bdc7d') }}</option>
							<option value="cache">{{ $t('blockera.localized.ru.d33d9fa47f14') }}</option>
						</select>
					</div>
					<p v-if="!usage.candidates.length">{{ $t('blockera.localized.ru.e0ebddce3acb') }}</p>
					<p v-else-if="!filteredFiles.length">{{ $t('blockera.localized.ru.604954fce867') }}</p>
					<div class="storage-files">
						<label v-for="file in filteredFiles.slice(0, visibleCount)" :key="file.id">
							<input v-model="selected" type="checkbox" :value="file.id" :disabled="loading" />
							<span
								><strong>{{ file.name }}</strong
								><small
									>{{ file.profile_name ?? $t('blockera.localized.ru.e88e170219d4') }} ·
									{{
										file.kind === 'backup'
											? $t('blockera.localized.ru.72f931bda23f')
											: $t('blockera.localized.ru.c461f270e27c')
									}}</small
								><small>{{ file.relative_path }}</small></span
							>
							<b>{{ size(file.bytes) }}</b>
						</label>
					</div>
					<button
						v-if="filteredFiles.length > visibleCount"
						class="btn"
						@click="visibleCount += 100"
					>
						{{ $t('blockera.localized.ru.b53ec8fb330b') }}
					</button>
					<div v-if="usage.candidates.length" class="storage-actions">
						<span>{{
							$t('blockera.dynamic.69f61f6366b5', {
								count: selectedFiles.length,
								size: size(selectedBytes),
							})
						}}</span>
						<button
							class="btn"
							:disabled="!selectedFiles.length || loading"
							@click="reviewing = true"
						>
							{{ $t('blockera.localized.ru.671101fc538d') }}
						</button>
					</div>
				</template>
			</div>
		</template>
	</section>
</template>

<style scoped>
.storage-panel {
	display: grid;
	gap: 1rem;
}
.storage-totals {
	display: grid;
	grid-template-columns: repeat(3, minmax(0, 1fr));
	gap: 0.7rem;
}
.storage-totals > div {
	padding: 1rem;
	display: grid;
	gap: 0.35rem;
	border-left: 1px solid var(--color-divider);
}
.storage-totals strong {
	font-size: 1.25rem;
}
.storage-note,
.storage-files small {
	color: var(--color-secondary);
	font-size: 0.8rem;
}
.storage-table-scroll {
	overflow: auto;
	max-height: 20rem;
}
table {
	width: 100%;
	border-collapse: collapse;
	text-align: left;
}
th,
td {
	padding: 0.65rem;
	border-bottom: 1px solid var(--color-divider);
}
td {
	white-space: nowrap;
}
.storage-cleanup {
	display: grid;
	gap: 0.8rem;
}
.storage-cleanup h4,
.storage-cleanup p {
	margin: 0;
}
.storage-filters,
.storage-actions {
	display: flex;
	gap: 0.6rem;
	align-items: center;
	flex-wrap: wrap;
}
.storage-filters input {
	flex: 1;
	min-width: 10rem;
}
.storage-filters select {
	padding: 0.7rem;
	border-radius: 0.5rem;
	background: var(--color-bg);
	color: var(--color-base);
}
.storage-files {
	max-height: 25rem;
	overflow: auto;
	display: grid;
	gap: 0.4rem;
}
.storage-files label {
	display: flex;
	gap: 0.7rem;
	padding: 0.7rem;
	align-items: center;
	border-bottom: 1px solid var(--color-divider);
}
.storage-files label > span {
	display: grid;
	gap: 0.2rem;
	min-width: 0;
	flex: 1;
	overflow-wrap: anywhere;
}
.storage-files b {
	white-space: nowrap;
	font-size: 0.85rem;
}
.storage-files input {
	flex: none;
}
.storage-review {
	max-height: 25rem;
	overflow: auto;
	padding-left: 1.2rem;
}
.storage-review li {
	padding: 0.35rem;
	overflow-wrap: anywhere;
}
.storage-review strong {
	display: block;
}
.storage-actions {
	justify-content: space-between;
}
.storage-danger,
.storage-delete {
	color: var(--color-red);
}
.storage-result,
.storage-warnings {
	overflow-wrap: anywhere;
}
@media (max-width: 600px) {
	.storage-totals {
		grid-template-columns: 1fr;
	}
}
</style>
