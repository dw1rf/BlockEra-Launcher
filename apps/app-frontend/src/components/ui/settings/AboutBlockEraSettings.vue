<script setup lang="ts">
import { ExternalIcon } from '@modrinth/assets'
import { Button } from '@modrinth/ui'
import { getVersion } from '@tauri-apps/api/app'

defineProps<{ onOpenOnboarding?: () => void }>()
const version = await getVersion()
// Official links confirmed by the BlockEra project owner and website.
const communityLinks = [
	{ name: 'blockera.dynamic.045bef7d2677', url: 'https://blockera.space/' },
	{ name: 'Discord', url: 'https://discord.gg/c5xAPdHhZW' },
	{ name: 'YouTube', url: 'https://www.youtube.com/@blockera.official' },
	{ name: 'TikTok', url: 'https://www.tiktok.com/@blockera.official' },
	{ name: 'blockera.dynamic.38947d9cfca8', url: 'https://t.me/Block_Era' },
]
</script>

<template>
	<div class="launcher-settings-page about-blockera">
		<header class="settings-page-header">
			<p>{{ $t('blockera.localized.ru.941475ecca2a') }}</p>
			<h2>BlockEra Launcher</h2>
			<span>{{ $t('blockera.dynamic.6f1508f8a3ca', { version }) }}</span>
			<div class="about-onboarding-action">
				<div>
					<strong>{{ $t('blockera.localized.ru.6cfa120f224c') }}</strong>
					<small>{{ $t('blockera.localized.ru.6f54e4358374') }}</small>
				</div>
				<Button @click="onOpenOnboarding?.()">{{
					$t('blockera.localized.ru.e4aa015edb0f')
				}}</Button>
			</div>
		</header>
		<section class="about-community" aria-labelledby="about-community-title">
			<h3 id="about-community-title">{{ $t('blockera.localized.ru.61987329f63d') }}</h3>
			<div class="about-links">
				<a
					v-for="link in communityLinks"
					:key="link.name"
					:href="link.url"
					target="_blank"
					rel="noopener noreferrer"
				>
					<span>{{ link.name.startsWith('blockera.') ? $t(link.name) : link.name }}</span
					><ExternalIcon aria-hidden="true" />
				</a>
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
	border-top: 1px solid var(--blockera-border);
	background: transparent;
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
</style>
