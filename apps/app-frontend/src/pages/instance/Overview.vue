<script setup lang="ts">
import { launcherMessage } from '@/helpers/launcher-language'
import { DownloadIcon, GameIcon, PackageIcon, PlayIcon, ReportIcon } from '@modrinth/assets'
import type { Version } from '@modrinth/utils'
import dayjs from 'dayjs'
import { computed, ref, watch } from 'vue'

import type ContextMenu from '@/components/ui/ContextMenu.vue'
import { formatJavaLabel } from '@/helpers/java-label'
import { get_optimal_jre_key, get_projects } from '@/helpers/profile'
import type { GameInstance } from '@/helpers/types'

const props = defineProps<{
	instance: GameInstance
	options: InstanceType<typeof ContextMenu>
	offline: boolean
	playing: boolean
	versions: Version[]
	installed: boolean
}>()
const emit = defineEmits<{ play: [] }>()

const modCount = ref(0)
const updateCount = ref(0)
const javaLabel = ref('')
const loading = ref(false)
const loadError = ref('')

const basePath = computed(() => `/instance/${encodeURIComponent(props.instance.path)}`)
const installLabel = computed(() => {
	switch (props.instance.install_stage) {
		case 'installed':
			return launcherMessage('blockera.localized.11c5a1b8fd12')
		case 'minecraft_installing':
		case 'pack_installing':
			return launcherMessage('blockera.ui.final.06be04d5698f')
		case 'pack_installed':
			return launcherMessage('blockera.ui.final.1f2137119c6f')
		default:
			return launcherMessage('blockera.ui.final.2214e1e16f17')
	}
})
const diagnostics = computed(() => {
	const issues: string[] = []
	if (props.instance.install_stage !== 'installed')
		issues.push(launcherMessage('blockera.ui.final.cd7275f9df74'))
	if (!props.instance.game_version) issues.push(launcherMessage('blockera.ui.final.22fa37035d09'))
	if (!props.instance.java_path && !javaLabel.value)
		issues.push(launcherMessage('blockera.ui.final.f510fa9a3d23'))
	if (loadError.value) issues.push(loadError.value)
	return issues
})

async function loadSummary() {
	loading.value = true
	loadError.value = ''
	try {
		const [projects, java] = await Promise.all([
			get_projects(props.instance.path, 'stale_while_revalidate_skip_offline'),
			get_optimal_jre_key(props.instance.path).catch(() => null),
		])
		const files = Object.values(projects ?? {}) as Array<{ update_version_id?: string }>
		modCount.value = files.length
		updateCount.value = files.filter((file) => file.update_version_id).length
		javaLabel.value = formatJavaLabel(java, '')
	} catch (error) {
		loadError.value = error instanceof Error ? error.message : String(error)
	} finally {
		loading.value = false
	}
}

watch(() => props.instance.path, loadSummary, { immediate: true })
</script>

<template>
	<div class="instance-overview" :aria-busy="loading">
		<section class="overview-grid">
			<article>
				<GameIcon /><span
					><small>MINECRAFT</small><strong>{{ instance.game_version }}</strong></span
				>
			</article>
			<article>
				<PackageIcon /><span
					><small>{{ $t('blockera.localized.ru.05e6bdf962da') }}</small
					><strong class="capitalize"
						>{{ instance.loader }} {{ instance.loader_version ?? '' }}</strong
					></span
				>
			</article>
			<article>
				<GameIcon /><span
					><small>JAVA</small
					><strong>{{ javaLabel || $t('blockera.ui.final.77c62e4e0868') }}</strong></span
				>
			</article>
			<article>
				<PackageIcon /><span
					><small>{{ $t('blockera.localized.ru.6c5d6bd2db49') }}</small
					><strong>{{ $t('blockera.ui.final.355298825954', { count: modCount }) }}</strong></span
				>
			</article>
			<article>
				<DownloadIcon /><span
					><small>{{ $t('blockera.localized.ru.90f804da8f0f') }}</small
					><strong>{{ updateCount || $t('blockera.ui.6eef6648406c') }}</strong></span
				>
			</article>
			<article>
				<PlayIcon /><span
					><small>{{ $t('blockera.localized.ru.3064cf1904f4') }}</small
					><strong>{{
						instance.last_played
							? dayjs(instance.last_played).format('DD.MM.YYYY HH:mm')
							: $t('blockera.ui.6e46a0f17494')
					}}</strong></span
				>
			</article>
		</section>

		<section class="overview-status">
			<div>
				<span>{{ $t('blockera.localized.ru.d3a5a8006ffa') }}</span>
				<h2>{{ installLabel }}</h2>
			</div>
			<div class="overview-actions">
				<button
					type="button"
					class="primary"
					:disabled="playing || instance.install_stage !== 'installed'"
					@click="emit('play')"
				>
					<PlayIcon />
					{{ playing ? $t('blockera.localized.ru.3c03709189c1') : $t('blockera.ui.5d12bd53552c') }}
				</button>
				<router-link :to="`${basePath}/content`">{{ $t('blockera.ui.75aad268487b') }}</router-link>
				<router-link :to="`${basePath}/worlds`">{{ $t('blockera.ui.8e4d9728828a') }}</router-link>
				<router-link :to="`${basePath}/logs`">{{ $t('blockera.ui.126dd3b70a5c') }}</router-link>
			</div>
		</section>

		<section class="overview-diagnostics" :class="{ healthy: diagnostics.length === 0 }">
			<ReportIcon aria-hidden="true" />
			<div>
				<strong>{{
					diagnostics.length
						? $t('blockera.localized.ru.95ca3e68b73f')
						: $t('blockera.localized.ru.ae658e4c59dc')
				}}</strong>
				<ul v-if="diagnostics.length">
					<li v-for="issue in diagnostics" :key="issue">{{ issue }}</li>
				</ul>
				<p v-else>{{ $t('blockera.localized.ru.3722cfc4c1ca') }}</p>
			</div>
			<button type="button" :disabled="loading" @click="loadSummary">
				{{
					loading
						? $t('blockera.localized.ru.350473a96835')
						: $t('blockera.localized.ru.f5a9c44898fc')
				}}
			</button>
		</section>
	</div>
</template>

<style scoped lang="scss">
.instance-overview {
	display: grid;
	gap: 1rem;
	padding: 1rem;
}
.overview-grid {
	display: grid;
	grid-template-columns: repeat(3, minmax(0, 1fr));
	gap: 0.75rem;
}
.overview-grid article {
	min-height: 5.5rem;
	display: flex;
	align-items: center;
	gap: 0.75rem;
	padding: 1rem;
	border-bottom: 1px solid var(--blockera-border, rgba(255, 255, 255, 0.08));
	background: rgba(20, 24, 36, 0.45);
}
.overview-grid svg {
	width: 1.25rem;
	color: var(--blockera-accent, #c084fc);
}
.overview-grid span {
	display: grid;
	gap: 0.25rem;
}
.overview-grid small {
	color: var(--color-secondary);
	font-size: 0.65rem;
	font-weight: 800;
	letter-spacing: 0.09em;
}
.overview-status,
.overview-diagnostics {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 1rem;
	padding: 1.15rem;
	background: rgba(28, 31, 46, 0.48);
}
.overview-status span {
	color: var(--blockera-accent, #c084fc);
	font-size: 0.67rem;
	font-weight: 800;
	letter-spacing: 0.1em;
}
.overview-status h2 {
	margin: 0.25rem 0 0;
}
.overview-actions {
	display: flex;
	flex-wrap: wrap;
	gap: 0.5rem;
}
.overview-actions button,
.overview-actions a,
.overview-diagnostics button {
	min-height: 2.25rem;
	display: inline-flex;
	align-items: center;
	gap: 0.4rem;
	padding: 0.55rem 0.8rem;
	color: var(--color-base);
	border: 1px solid transparent;
	border-radius: 0.65rem;
	background: rgba(255, 255, 255, 0.06);
	cursor: pointer;
}
.overview-actions .primary {
	color: white;
	border-color: transparent;
	background: var(--blockera-accent-strong, #8b36e0);
}
.overview-diagnostics {
	justify-content: flex-start;
	border-left: 3px solid var(--blockera-warning, #e9b949);
}
.overview-diagnostics.healthy {
	border-left-color: var(--blockera-success, #62d49b);
}
.overview-diagnostics > svg {
	width: 1.5rem;
}
.overview-diagnostics > div {
	flex: 1;
}
.overview-diagnostics p,
.overview-diagnostics ul {
	margin: 0.35rem 0 0;
	color: var(--color-secondary);
}
@media (max-width: 1180px) {
	.overview-grid {
		grid-template-columns: repeat(2, minmax(0, 1fr));
	}
	.overview-status {
		align-items: flex-start;
		flex-direction: column;
	}
}
</style>
