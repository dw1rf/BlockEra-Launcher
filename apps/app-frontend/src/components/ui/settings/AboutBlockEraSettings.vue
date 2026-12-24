<script setup lang="ts">
import { ExternalIcon } from '@modrinth/assets'
import { Button } from '@modrinth/ui'
import { getVersion } from '@tauri-apps/api/app'

defineProps<{ onOpenOnboarding?: () => void }>()
const version = await getVersion()
// Verified community links from the official BlockEra website.
const communityLinks = [
	{ name: 'Сайт', url: 'https://blockera.space/' },
	{ name: 'Discord', url: 'https://discord.gg/c5xAPdHhZW' },
	{ name: 'YouTube', url: null },
	{ name: 'TikTok', url: null },
	{ name: 'Telegram · Новости', url: 'https://t.me/Block_Era' },
]
</script>

<template>
	<div class="launcher-settings-page about-blockera">
		<header class="settings-page-header">
			<p>О ПРОЕКТЕ</p>
			<h2>BlockEra Launcher</h2>
			<span>Версия {{ version }} · Бесплатный лаунчер для ваших миров и сборок.</span>
			<div class="about-onboarding-action">
				<div>
					<strong>Мастер первого запуска</strong>
					<small>Аккаунт, первая сборка и проверка Java.</small>
				</div>
				<Button @click="onOpenOnboarding?.()">Открыть мастер</Button>
			</div>
		</header>
		<section class="about-community" aria-labelledby="about-community-title">
			<h3 id="about-community-title">Сообщество BlockEra</h3>
			<div class="about-links">
				<template v-for="link in communityLinks" :key="link.name">
					<a v-if="link.url" :href="link.url" target="_blank" rel="noopener noreferrer">
						<span>{{ link.name }}</span
						><ExternalIcon aria-hidden="true" />
					</a>
					<div v-else class="unpublished-link">
						<span>{{ link.name }}</span
						><small>Ссылка пока не опубликована</small>
					</div>
				</template>
			</div>
		</section>
	</div>
</template>

<style scoped>
.about-onboarding-action {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 1rem;
	margin-top: 1.25rem;
	padding: 1rem;
	border: 1px solid var(--blockera-border);
	border-radius: var(--blockera-radius-md);
	background: var(--blockera-surface);
}

.about-onboarding-action > div {
	display: flex;
	flex-direction: column;
	gap: 0.25rem;
}

.about-onboarding-action small {
	color: var(--blockera-text-secondary);
}
.about-community {
	margin-top: 1.5rem;
}
.about-community h3 {
	margin: 0 0 0.75rem;
	font-size: 1.1rem;
	font-weight: 600;
}
.about-links {
	display: grid;
	grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr));
	gap: 0.75rem;
}
.about-links > * {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 0.75rem;
	min-height: 3rem;
	padding: 0.75rem 1rem;
	border: 1px solid var(--blockera-border);
	border-radius: var(--blockera-radius-md);
	background: var(--blockera-surface);
	color: var(--blockera-text);
	text-decoration: none;
}
.about-links a:hover {
	border-color: var(--blockera-glass-border-active);
}
.about-links a:focus-visible {
	outline: 2px solid var(--blockera-focus);
	outline-offset: 2px;
}
.about-links svg {
	width: 1rem;
	height: 1rem;
}
.unpublished-link {
	flex-direction: column;
	align-items: flex-start;
	gap: 0.25rem;
	color: var(--blockera-text-secondary);
}
.unpublished-link small {
	font-size: 0.75rem;
}
</style>
