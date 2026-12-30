<script setup>
import { PlusIcon } from '@modrinth/assets'
import { Button, injectNotificationManager } from '@modrinth/ui'
import { computed, onUnmounted, ref, shallowRef } from 'vue'
import { useRoute } from 'vue-router'

import { NewInstanceImage } from '@/assets/icons'
import heroVibrant from '@/assets/launcher/cinematic/hero-cinematic-v2.webp'
import InstanceCreationModal from '@/components/ui/InstanceCreationModal.vue'
import NavTabs from '@/components/ui/NavTabs.vue'
import { profile_listener } from '@/helpers/events.js'
import { list } from '@/helpers/profile.js'
import { useBreadcrumbs } from '@/store/breadcrumbs.js'

const { handleError } = injectNotificationManager()
const route = useRoute()
const breadcrumbs = useBreadcrumbs()

breadcrumbs.setRootContext({ name: 'Library', link: route.path })

const instances = shallowRef(await list().catch(handleError))
const downloadedCount = computed(
	() => instances.value.filter((instance) => instance.linked_data).length,
)
const customCount = computed(
	() => instances.value.filter((instance) => !instance.linked_data).length,
)

const offline = ref(!navigator.onLine)
window.addEventListener('offline', () => {
	offline.value = true
})
window.addEventListener('online', () => {
	offline.value = false
})

const unlistenProfile = await profile_listener(async () => {
	instances.value = await list().catch(handleError)
})
onUnmounted(() => {
	unlistenProfile()
})
</script>

<template>
	<main class="library-page" :style="{ '--library-hero': `url(${heroVibrant})` }">
		<section class="library-hero">
			<div>
				<p class="eyebrow">БИБЛИОТЕКА</p>
				<h1>Мои сборки</h1>
				<p class="library-subtitle">Все ваши миры, модпаки и профили запуска — в одном месте.</p>
			</div>
			<div class="library-stats" aria-label="Статистика библиотеки">
				<div>
					<strong>{{ instances.length }}</strong
					><span>всего</span>
				</div>
				<div>
					<strong>{{ downloadedCount }}</strong
					><span>готовых</span>
				</div>
				<div>
					<strong>{{ customCount }}</strong
					><span>своих</span>
				</div>
			</div>
			<Button color="primary" :disabled="offline" @click="$refs.installationModal.show()">
				<PlusIcon />
				Создать
			</Button>
		</section>

		<section class="library-workspace">
			<NavTabs
				class="library-tabs"
				:links="[
					{ label: 'Все сборки', href: `/library` },
					{ label: 'Загруженные', href: `/library/downloaded` },
					{ label: 'Пользовательские', href: `/library/custom` },
					{ label: 'Рекомендуемые', href: `/library/recommended` },
					{ label: 'Shared with me', href: `/library/shared`, shown: false },
					{ label: 'Saved', href: `/library/saved`, shown: false },
				]"
			/>
			<template v-if="instances.length > 0 || route.path.startsWith('/library/recommended')">
				<RouterView :instances="instances" />
			</template>
			<div v-else class="no-instance">
				<div class="icon"><NewInstanceImage /></div>
				<h3>Сборок пока нет</h3>
				<p>Создайте первую сборку или установите готовую из каталога.</p>
				<Button color="primary" :disabled="offline" @click="$refs.installationModal.show()">
					<PlusIcon /> Создать
				</Button>
			</div>
		</section>
		<InstanceCreationModal ref="installationModal" />
	</main>
</template>

<style lang="scss" scoped>
.library-page {
	min-height: 100%;
	padding: 1.5rem 2rem 2rem;
	box-sizing: border-box;
	overflow: visible;
	background:
		radial-gradient(circle at 82% 4%, rgba(126, 34, 206, 0.16), transparent 28rem), #060a12;
}

.library-hero {
	position: relative;
	display: grid;
	grid-template-columns: minmax(0, 1fr) auto auto;
	align-items: center;
	gap: 2rem;
	min-height: 11rem;
	padding: 1.65rem 1.8rem;
	overflow: hidden;
	border-radius: 0.8rem;
	background:
		linear-gradient(
			90deg,
			rgba(5, 9, 18, 0.98) 0%,
			rgba(7, 11, 20, 0.86) 50%,
			rgba(8, 10, 17, 0.36) 100%
		),
		var(--library-hero) center 57% / cover;
	box-shadow: none;
}

.eyebrow {
	margin: 0 0 0.55rem;
	color: #c084fc;
	font-size: 0.72rem;
	font-weight: 750;
	letter-spacing: 0.14em;
}

.library-hero h1 {
	margin: 0;
	color: #fff;
	font-size: clamp(2rem, 3vw, 3rem);
	line-height: 1;
}

.library-subtitle {
	max-width: 34rem;
	margin: 0.75rem 0 0;
	color: rgba(226, 232, 240, 0.72);
	font-size: 1rem;
}

.library-stats {
	display: flex;
	gap: 0.55rem;
}

.library-stats div {
	display: flex;
	flex-direction: column;
	align-items: center;
	min-width: 4.7rem;
	padding: 0.75rem 0.9rem;
	border-left: 1px solid rgba(255, 255, 255, 0.2);
	background: transparent;
}

.library-stats strong {
	color: #fff;
	font-size: 1.3rem;
}
.library-stats span {
	color: rgba(226, 232, 240, 0.58);
	font-size: 0.72rem;
}

.library-workspace {
	display: flex;
	flex-direction: column;
	gap: 1rem;
	margin-top: 1rem;
	padding: 1.1rem;
	border-top: 1px solid rgba(255, 255, 255, 0.13);
	background: rgba(12, 17, 27, 0.42);
}

.library-tabs {
	align-self: flex-start;
	border: 0;
	border-radius: 0;
	background: transparent;
	box-shadow: none;
	backdrop-filter: none;
}

:deep(.library-tabs .blockera-nav-tab) {
	border-radius: 0;
}

:deep(.library-tabs .blockera-nav-tab.active) {
	background: transparent;
	border-color: transparent;
	box-shadow: inset 0 -2px 0 #a855f7;
}

:deep(.library-workspace > .flex.gap-2) {
	padding: 0.25rem;
	background: transparent;
}

:deep(.library-workspace .iconified-input input),
:deep(.library-workspace button) {
	transition:
		transform 180ms cubic-bezier(0.22, 1, 0.36, 1),
		border-color 180ms cubic-bezier(0.22, 1, 0.36, 1),
		background-color 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

:deep(.library-workspace .instances) {
	grid-template-columns: repeat(auto-fill, minmax(18rem, 1fr));
	gap: 0.8rem;
}

:deep(.library-workspace .instances > div > div) {
	min-height: 10rem;
	border: 1px solid transparent;
	background: rgba(22, 29, 43, 0.76) !important;
	box-shadow: none;
}

:deep(.library-workspace .instances > div > div:hover) {
	transform: translateY(-2px);
	border-color: rgba(168, 85, 247, 0.34);
}

.no-instance {
	display: flex;
	flex-direction: column;
	align-items: center;
	justify-content: center;
	height: 100%;
	gap: var(--gap-md);
	min-height: 22rem;
	color: var(--color-secondary);

	p,
	h3 {
		margin: 0;
	}

	.icon {
		svg {
			width: 10rem;
			height: 10rem;
		}
	}
}

@media (max-width: 980px) {
	.library-hero {
		grid-template-columns: 1fr auto;
	}
	.library-stats {
		display: none;
	}
}

@media (max-width: 1280px), (max-height: 820px) {
	.library-page {
		display: flex;
		flex-direction: column;
		height: 100%;
		min-height: 0;
		overflow: hidden;
		padding: 0.8rem 1rem 1rem;
	}
	.library-hero {
		flex: 0 0 auto;
		min-height: 6rem;
		gap: 1rem;
		padding: 0.8rem 1rem;
	}
	.library-hero h1 {
		font-size: 2rem;
	}
	.library-subtitle {
		margin-top: 0.35rem;
		font-size: 0.84rem;
	}
	.library-workspace {
		flex: 1 1 auto;
		min-height: 0;
		overflow-y: auto;
		gap: 0.55rem;
		margin-top: 0.6rem;
		padding: 0.65rem;
	}
	:deep(.library-workspace .instances > div > div) {
		min-height: 7rem;
	}
	.no-instance {
		min-height: 12rem;
	}
	.no-instance .icon svg {
		width: 5rem;
		height: 5rem;
	}
}

@media (prefers-reduced-motion: no-preference) {
	.library-hero,
	.library-workspace {
		animation: library-enter 350ms cubic-bezier(0.22, 1, 0.36, 1) both;
	}
	.library-workspace {
		animation-delay: 70ms;
	}
}

@keyframes library-enter {
	from {
		opacity: 0;
		transform: translateY(8px);
	}
	to {
		opacity: 1;
		transform: translateY(0);
	}
}
</style>
