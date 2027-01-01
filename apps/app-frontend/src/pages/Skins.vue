<script setup lang="ts">
import {
	EditIcon,
	ExcitedRinthbot,
	LogInIcon,
	PaintbrushIcon,
	PlusIcon,
	SpinnerIcon,
	TrashIcon,
	UpdatedIcon,
} from '@modrinth/assets'
import {
	Button,
	ButtonStyled,
	ConfirmModal,
	injectNotificationManager,
	SkinButton,
	SkinLikeTextButton,
	SkinPreviewRenderer,
} from '@modrinth/ui'
import { arrayBufferToBase64 } from '@modrinth/utils'
import { computedAsync } from '@vueuse/core'
import type { Ref } from 'vue'
import { computed, inject, ref, useTemplateRef, watch } from 'vue'

import steveSkin from '@/assets/skins/steve.png'
import type AccountsCard from '@/components/ui/AccountsCard.vue'
import EditSkinModal from '@/components/ui/skin/EditSkinModal.vue'
import SelectCapeModal from '@/components/ui/skin/SelectCapeModal.vue'
import SkinWorkshop from '@/components/ui/skin/SkinWorkshop.vue'
import UploadSkinModal from '@/components/ui/skin/UploadSkinModal.vue'
import { trackEvent } from '@/helpers/analytics'
import { get_default_user, login as login_flow, users } from '@/helpers/auth'
import type { RenderResult } from '@/helpers/rendering/batch-skin-renderer.ts'
import { generateSkinPreviews, skinBlobUrlMap } from '@/helpers/rendering/batch-skin-renderer.ts'
import { get as getSettings } from '@/helpers/settings.ts'
import type { Cape, Skin, SkinTextureUrl } from '@/helpers/skins.ts'
import {
	equip_skin,
	filterDefaultSkins,
	filterSavedSkins,
	get_available_capes,
	get_available_skins,
	get_normalized_skin_texture,
	normalize_skin_texture,
	remove_custom_skin,
	set_default_cape,
} from '@/helpers/skins.ts'
import { handleSevereError } from '@/store/error'
const editSkinModal = useTemplateRef('editSkinModal')
const selectCapeModal = useTemplateRef('selectCapeModal')
const uploadSkinModal = useTemplateRef('uploadSkinModal')

const notifications = injectNotificationManager()
const { handleError } = notifications

const settings = ref(await getSettings())
const skins = ref<Skin[]>([])
const capes = ref<Cape[]>([])

const accountsCard = inject('accountsCard') as Ref<typeof AccountsCard>
const accountRevision = inject<Ref<number>>('accountRevision')
const currentUser = ref<Awaited<ReturnType<typeof users>>[number]>()
const currentUserId = ref<string | undefined>(undefined)
const workshop = ref<{ skin?: Skin; accountId?: string } | null>(null)

function openWorkshop(skin?: Skin) {
	workshop.value = { skin, accountId: currentUserId.value }
}

const username = computed(() => currentUser.value?.profile?.name ?? undefined)
const offlineAccount = computed(() => currentUser.value?.account_type === 'pirate')
const selectedSkin = ref<Skin | null>(null)
const defaultCape = ref<Cape>()

const originalSelectedSkin = ref<Skin | null>(null)
const originalDefaultCape = ref<Cape>()

const savedSkins = computed(() => {
	try {
		return filterSavedSkins(skins.value)
	} catch (error) {
		handleError(error as Error)
		return []
	}
})
const defaultSkins = computed(() => filterDefaultSkins(skins.value))

const currentCape = computed(() => {
	if (selectedSkin.value?.cape_id) {
		const overrideCape = capes.value.find((c) => c.id === selectedSkin.value?.cape_id)
		if (overrideCape) {
			return overrideCape
		}
	}
	return defaultCape.value
})

const skinTexture = computedAsync(async () => {
	if (selectedSkin.value?.texture) {
		return await get_normalized_skin_texture(selectedSkin.value)
	} else {
		return ''
	}
})
const capeTexture = computed(() => currentCape.value?.texture)
const skinVariant = computed(() => selectedSkin.value?.variant)
const skinNametag = computed(() =>
	settings.value.hide_nametag_skins_page ? undefined : username.value,
)

const deleteSkinModal = ref()
const skinToDelete = ref<Skin | null>(null)

function confirmDeleteSkin(skin: Skin) {
	skinToDelete.value = skin
	deleteSkinModal.value?.show()
}

async function deleteSkin() {
	if (!skinToDelete.value) return
	await remove_custom_skin(skinToDelete.value).catch(handleError)
	await loadSkins()
	skinToDelete.value = null
}

async function loadCapes() {
	try {
		capes.value = (await get_available_capes()) ?? []
		defaultCape.value = capes.value.find((c) => c.is_equipped)
		originalDefaultCape.value = defaultCape.value
	} catch (error) {
		if (currentUser.value && error instanceof Error) {
			handleError(error)
		}
	}
}

async function loadSkins() {
	try {
		skins.value = (await get_available_skins()) ?? []
		generateSkinPreviews(skins.value, capes.value)
		selectedSkin.value = skins.value.find((s) => s.is_equipped) ?? null
		originalSelectedSkin.value = selectedSkin.value
	} catch (error) {
		if (currentUser.value && error instanceof Error) {
			handleError(error)
		}
	}
}

async function changeSkin(newSkin: Skin) {
	const previousSkin = selectedSkin.value
	const previousSkinsList = [...skins.value]

	skins.value = skins.value.map((skin) => {
		return {
			...skin,
			is_equipped: skin.texture_key === newSkin.texture_key,
		}
	})

	selectedSkin.value = skins.value.find((s) => s.texture_key === newSkin.texture_key) || null

	try {
		await equip_skin(newSkin)
		if (accountsCard.value) {
			await accountsCard.value.refreshValues()
		}
	} catch (error) {
		selectedSkin.value = previousSkin
		skins.value = previousSkinsList

		if ((error as { message?: string })?.message?.includes('429 Too Many Requests')) {
			notifications.addNotification({
				type: 'error',
				title: 'Slow down!',
				text: "You're changing your skin too frequently. Mojang's servers have temporarily blocked further requests. Please wait a moment before trying again.",
			})
		} else {
			handleError(error as Error)
		}
	}
}

async function handleCapeSelected(cape: Cape | undefined) {
	const previousDefaultCape = defaultCape.value
	const previousCapesList = [...capes.value]

	capes.value = capes.value.map((c) => ({
		...c,
		is_equipped: cape ? c.id === cape.id : false,
	}))

	defaultCape.value = cape ? capes.value.find((c) => c.id === cape.id) : undefined

	try {
		await set_default_cape(cape)
	} catch (error) {
		defaultCape.value = previousDefaultCape
		capes.value = previousCapesList

		if ((error as { message?: string })?.message?.includes('429 Too Many Requests')) {
			notifications.addNotification({
				type: 'error',
				title: 'Slow down!',
				text: "You're changing your cape too frequently. Mojang's servers have temporarily blocked further requests. Please wait a moment before trying again.",
			})
		} else {
			handleError(error as Error)
		}
	}
}

async function onSkinSaved() {
	await Promise.all([loadCapes(), loadSkins()])
}

async function onWorkshopSaved() {
	await onSkinSaved()
	await accountsCard.value?.refreshValues()
}

async function loadCurrentUser() {
	try {
		const defaultId = await get_default_user()
		currentUserId.value = defaultId ?? undefined

		const allAccounts = await users()
		currentUser.value = allAccounts.find((acc) => acc.profile.id === defaultId)
	} catch (e) {
		handleError(e as Error)
		currentUser.value = undefined
		currentUserId.value = undefined
	}
}

function getBakedSkinTextures(skin: Skin): RenderResult | undefined {
	const key = `${skin.texture_key}+${skin.variant}+${skin.cape_id ?? 'no-cape'}`
	return skinBlobUrlMap.get(key)
}

async function login() {
	accountsCard.value.setLoginDisabled(true)
	const loggedIn = await login_flow().catch(handleSevereError)

	if (loggedIn && accountsCard) {
		await accountsCard.value.refreshValues()
	}

	trackEvent('AccountLogIn')
	accountsCard.value.setLoginDisabled(false)
}

function openUploadSkinModal(e: MouseEvent) {
	uploadSkinModal.value?.show(e)
}

function onSkinFileUploaded(buffer: ArrayBuffer) {
	const fakeEvent = new MouseEvent('click')
	const originalSkinTexUrl = `data:image/png;base64,` + arrayBufferToBase64(buffer)
	normalize_skin_texture(originalSkinTexUrl).then((skinTextureNormalized: Uint8Array) => {
		const skinTexUrl: SkinTextureUrl = {
			original: originalSkinTexUrl,
			normalized: `data:image/png;base64,` + arrayBufferToBase64(skinTextureNormalized),
		}
		if (editSkinModal.value && editSkinModal.value.shouldRestoreModal) {
			editSkinModal.value.restoreWithNewTexture(skinTexUrl)
		} else {
			editSkinModal.value?.showNew(fakeEvent, skinTexUrl)
		}
	})
}

function onUploadCanceled() {
	editSkinModal.value?.restoreModal()
}

watch(
	() => selectedSkin.value?.cape_id,
	() => {},
)

if (accountRevision) {
	watch(accountRevision, () => void checkUserChanges())
}

async function checkUserChanges() {
	try {
		const defaultId = await get_default_user()
		if (defaultId !== currentUserId.value) {
			await loadCurrentUser()
			await loadCapes()
			await loadSkins()
		}
	} catch (error) {
		if (currentUser.value && error instanceof Error) {
			handleError(error)
		}
	}
}

await Promise.all([loadCapes(), loadSkins(), loadCurrentUser()])
</script>

<template>
	<EditSkinModal
		ref="editSkinModal"
		:capes="capes"
		:default-cape="defaultCape"
		:offline="offlineAccount"
		@saved="onSkinSaved"
		@deleted="() => loadSkins()"
		@open-upload-modal="openUploadSkinModal"
	/>
	<SelectCapeModal ref="selectCapeModal" :capes="capes" @select="handleCapeSelected" />
	<UploadSkinModal
		ref="uploadSkinModal"
		@uploaded="onSkinFileUploaded"
		@canceled="onUploadCanceled"
	/>
	<ConfirmModal
		ref="deleteSkinModal"
		:title="$t('blockera.localized.ru.0588d9045299')"
		:description="$t('blockera.localized.ru.d7ff8f8e316b')"
		:proceed-label="$t('blockera.ui.e963907dac5c')"
		@proceed="deleteSkin"
	/>

	<SkinWorkshop
		v-if="workshop"
		:initial-skin="workshop.skin"
		:templates="defaultSkins"
		:saved-skins="savedSkins"
		:donor-image="(skin) => getBakedSkinTextures(skin)?.forwards"
		:account-id="workshop.accountId"
		:active-account-id="currentUserId"
		:player-name="username"
		@close="workshop = null"
		@saved="onWorkshopSaved"
	/>
	<main v-else class="skin-studio">
		<header class="studio-hero">
			<div>
				<p class="studio-eyebrow">{{ $t('blockera.localized.ru.bf0097f03384') }}</p>
				<h1>{{ $t('blockera.skin-studio.wardrobe') }}</h1>
				<p>
					{{ $t('blockera.localized.ru.01a828e0a0e5') }}
				</p>
			</div>
			<div class="studio-actions">
				<button v-if="currentUser" class="upload-action import-action" @click="openUploadSkinModal">
					<PlusIcon /> {{ $t('blockera.localized.ru.451828ad8edc') }}
				</button>
				<button class="upload-action" @click="openWorkshop(selectedSkin ?? undefined)">
					<PaintbrushIcon /> {{ $t('blockera.skin-studio.title') }}
				</button>
			</div>
		</header>
		<div v-if="currentUser && offlineAccount" class="offline-skin-notice">
			<UpdatedIcon />
			<div>
				<strong>{{ $t('blockera.localized.ru.f0c7bfb6b306') }}</strong>
				<span>{{ $t('blockera.localized.ru.092702a8247e') }}</span>
			</div>
		</div>

		<div v-if="currentUser" class="skin-layout">
			<div class="preview-panel">
				<div class="panel-heading">
					<div>
						<p>{{ $t('blockera.localized.ru.e650b16396b5') }}</p>
						<h2>{{ username || $t('blockera.localized.ru.de666642d765') }}</h2>
					</div>
					<span class="equipped-pill"
						><UpdatedIcon /> {{ $t('blockera.localized.ru.667904ef22a4') }}</span
					>
				</div>
				<div class="preview-container">
					<SkinPreviewRenderer
						:cape-src="capeTexture"
						:texture-src="skinTexture || steveSkin"
						:variant="skinVariant || 'CLASSIC'"
						:nametag="skinNametag"
						:initial-rotation="Math.PI / 8"
						:scale="1.08"
						:fov="36"
						hint="Потяните, чтобы повернуть"
					>
						<template v-if="!offlineAccount" #subtitle>
							<ButtonStyled :disabled="!!selectedSkin?.cape_id">
								<button
									v-tooltip="
										selectedSkin?.cape_id ? $t('blockera.localized.ru.5be9cc339bae') : undefined
									"
									:disabled="!!selectedSkin?.cape_id"
									@click="
										(e: MouseEvent) =>
											selectCapeModal?.show(
												e,
												selectedSkin?.texture_key,
												currentCape,
												skinTexture,
												skinVariant,
											)
									"
								>
									<UpdatedIcon />
									{{ $t('blockera.localized.ru.a6d87e5205b3') }}
								</button>
							</ButtonStyled>
						</template>
					</SkinPreviewRenderer>
				</div>
				<div class="preview-footer">
					<div>
						<span>{{ $t('blockera.skin-studio.model') }}</span
						><strong>{{
							skinVariant === 'SLIM'
								? $t('blockera.skin-studio.slim')
								: $t('blockera.skin-studio.classic')
						}}</strong>
					</div>
					<div>
						<span>{{
							offlineAccount
								? $t('blockera.localized.ru.5b16fcdd971f')
								: $t('blockera.localized.ru.63f532629139')
						}}</span
						><strong>{{
							offlineAccount
								? 'Offline'
								: currentCape?.name || $t('blockera.localized.ru.92250813ceb7')
						}}</strong>
					</div>
				</div>
			</div>

			<div class="skins-container">
				<section class="skin-section">
					<div class="library-heading">
						<div>
							<p>{{ $t('blockera.localized.ru.3460cdb083fa') }}</p>
							<h2>{{ $t('blockera.localized.ru.5503671994fb') }}</h2>
						</div>
						<span>{{ savedSkins.length }} сохранено</span>
					</div>
					<div class="skin-card-grid">
						<SkinLikeTextButton class="skin-card" @click="openWorkshop()">
							<template #icon>
								<PlusIcon class="size-8" />
							</template>
							<span>{{ $t('blockera.localized.ru.39dba5c0f609') }}</span>
						</SkinLikeTextButton>

						<SkinButton
							v-for="skin in savedSkins"
							:key="`saved-skin-${skin.texture_key}`"
							class="skin-card"
							:forward-image-src="getBakedSkinTextures(skin)?.forwards"
							:backward-image-src="getBakedSkinTextures(skin)?.backwards"
							:selected="selectedSkin === skin"
							@select="changeSkin(skin)"
						>
							<template #overlay-buttons>
								<Button
									v-tooltip="$t('blockera.skin-studio.title')"
									:aria-label="$t('blockera.skin-studio.title')"
									class="pointer-events-auto"
									icon-only
									@click.stop="openWorkshop(skin)"
									><PaintbrushIcon
								/></Button>
								<Button
									color="green"
									:aria-label="$t('blockera.localized.ru.81eb05bb4b08')"
									class="pointer-events-auto"
									@click.stop="(e: MouseEvent) => editSkinModal?.show(e, skin)"
								>
									<EditIcon /> {{ $t('blockera.ui.5301648dcf6b') }}
								</Button>
								<Button
									v-show="!skin.is_equipped"
									v-tooltip="$t('blockera.localized.ru.12efd8f63da2')"
									:aria-label="$t('blockera.localized.ru.12efd8f63da2')"
									color="red"
									class="!rounded-[100%] pointer-events-auto"
									icon-only
									@click.stop="() => confirmDeleteSkin(skin)"
								>
									<TrashIcon />
								</Button>
							</template>
						</SkinButton>
					</div>
				</section>

				<section class="skin-section defaults-section">
					<div class="library-heading">
						<div>
							<p>{{ $t('blockera.localized.ru.0026af54ba36') }}</p>
							<h2>{{ $t('blockera.skin-studio.standard') }}</h2>
						</div>
						<span>{{ defaultSkins.length }} доступно</span>
					</div>
					<div class="skin-card-grid">
						<SkinButton
							v-for="skin in defaultSkins"
							:key="`default-skin-${skin.texture_key}`"
							class="skin-card"
							:forward-image-src="getBakedSkinTextures(skin)?.forwards"
							:backward-image-src="getBakedSkinTextures(skin)?.backwards"
							:selected="selectedSkin === skin"
							:tooltip="skin.name"
							@select="changeSkin(skin)"
						/>
					</div>
				</section>
			</div>
		</div>

		<div v-else class="signin-panel">
			<div
				class="bg-bg-raised card-shadow rounded-lg p-7 flex flex-col gap-5 shadow-md relative max-w-xl w-full mx-auto"
			>
				<img
					:src="ExcitedRinthbot"
					alt=""
					class="absolute -top-28 right-8 md:right-20 h-28 w-auto"
				/>
				<div
					class="absolute top-0 left-0 w-full h-[1px] opacity-40 bg-gradient-to-r from-transparent via-brand to-transparent"
					style="
						background: linear-gradient(
							to right,
							transparent 2rem,
							var(--color-brand) calc(100% - 13rem),
							var(--color-brand) calc(100% - 5rem),
							transparent calc(100% - 2rem)
						);
					"
				></div>

				<div class="flex flex-col gap-5">
					<h1 class="text-3xl font-extrabold m-0">
						{{ $t('blockera.localized.ru.77c754815662') }}
					</h1>
					<p class="text-lg m-0">
						{{ $t('blockera.localized.ru.e9a211c3c8fa') }}
					</p>
					<ButtonStyled v-show="accountsCard" color="brand" :disabled="accountsCard.loginDisabled">
						<button :disabled="accountsCard.loginDisabled" @click="login">
							<LogInIcon v-if="!accountsCard.loginDisabled" />
							<SpinnerIcon v-else class="animate-spin" />
							{{ $t('blockera.localized.ru.1d7fb04548b9') }}
						</button>
					</ButtonStyled>
				</div>
			</div>
		</div>
	</main>
</template>

<style lang="scss" scoped>
.skin-studio {
	min-height: 100%;
	padding: 1.5rem 2rem 2rem;
	box-sizing: border-box;
	overflow-y: auto;
	background:
		radial-gradient(circle at 78% 0%, rgba(126, 34, 206, 0.17), transparent 31rem), #060a12;
	color: #f8fafc;
	--smooth: cubic-bezier(0.22, 1, 0.36, 1);
}

.studio-hero {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 2rem;
	min-height: 8rem;
	padding: 1.5rem 1.7rem;
	border-radius: 0.8rem;
	background:
		linear-gradient(110deg, rgba(19, 11, 35, 0.96), rgba(9, 13, 23, 0.91)),
		radial-gradient(circle at 80% 30%, rgba(147, 51, 234, 0.2), transparent 24rem);
	box-shadow: none;
}

.studio-eyebrow,
.panel-heading p,
.library-heading p {
	margin: 0 0 0.45rem;
	color: #c084fc;
	font-size: 0.68rem;
	font-weight: 750;
	letter-spacing: 0.12em;
}

.studio-hero h1 {
	margin: 0;
	font-size: clamp(2.1rem, 3vw, 3rem);
	line-height: 1;
}

.studio-hero > div > p:last-child {
	max-width: 42rem;
	margin: 0.72rem 0 0;
	color: rgba(203, 213, 225, 0.72);
	font-size: 0.94rem;
}

.upload-action {
	display: inline-flex;
	align-items: center;
	gap: 0.55rem;
	min-height: 3rem;
	padding: 0 1.2rem;
	border: 1px solid transparent;
	border-radius: 0.72rem;
	background: #7535d5;
	box-shadow: none;
	color: white;
	font: inherit;
	font-weight: 700;
	cursor: pointer;
	transition:
		transform 180ms var(--smooth),
		filter 180ms ease;
}
.studio-actions {
	display: flex;
	flex-wrap: wrap;
	justify-content: flex-end;
	gap: 0.55rem;
}
.import-action {
	background: rgba(255, 255, 255, 0.07);
	box-shadow: none;
}

.upload-action:hover {
	transform: translateY(-2px);
	filter: brightness(1.08);
}
.upload-action svg {
	width: 1.15rem;
}

.offline-skin-notice {
	display: flex;
	align-items: flex-start;
	gap: 0.8rem;
	margin-top: 1rem;
	padding: 0.9rem 1rem;
	border-left: 3px solid #a855f7;
	background: rgba(91, 33, 182, 0.14);
	color: #e9d5ff;
}
.offline-skin-notice > svg {
	width: 1.2rem;
	flex: 0 0 auto;
}
.offline-skin-notice div {
	display: flex;
	flex-direction: column;
	gap: 0.2rem;
}
.offline-skin-notice span {
	color: rgba(226, 232, 240, 0.68);
	font-size: 0.8rem;
	line-height: 1.45;
}

.skin-layout {
	display: grid;
	grid-template-columns: minmax(20rem, 0.86fr) minmax(32rem, 1.7fr);
	gap: 1rem;
	margin-top: 1rem;
}

.preview-panel,
.skins-container {
	border-top: 1px solid rgba(255, 255, 255, 0.14);
	box-shadow: none;
}

.preview-panel {
	position: sticky;
	top: 1rem;
	align-self: start;
	height: calc(100vh - 8rem);
	min-height: 34rem;
	overflow: hidden;
	padding: 1.2rem;
	box-sizing: border-box;
	background:
		radial-gradient(circle at 50% 40%, rgba(147, 51, 234, 0.2), transparent 48%),
		var(--blockera-glass-panel);
	backdrop-filter: blur(var(--blockera-glass-blur)) saturate(125%);
}

.panel-heading,
.library-heading {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 1rem;
}

.panel-heading h2,
.library-heading h2 {
	margin: 0;
	font-size: 1.18rem;
}

.equipped-pill {
	display: inline-flex;
	align-items: center;
	gap: 0.35rem;
	padding: 0.42rem 0;
	color: #d8b4fe;
	font-size: 0.68rem;
	font-weight: 700;
}

.equipped-pill svg {
	width: 0.9rem;
}

.preview-container {
	height: calc(100% - 7.4rem);
	min-height: 26rem;
}

.preview-container :deep(button) {
	border-color: transparent;
	background: rgba(49, 24, 82, 0.5);
	color: #e9d5ff;
}

.preview-footer {
	display: grid;
	grid-template-columns: 1fr 1fr;
	gap: 0.65rem;
}

.preview-footer div {
	display: flex;
	flex-direction: column;
	gap: 0.2rem;
	padding: 0.65rem 0.75rem;
	border-top: 1px solid rgba(255, 255, 255, 0.1);
	background: transparent;
}

.preview-footer span {
	color: rgba(148, 163, 184, 0.72);
	font-size: 0.62rem;
}
.preview-footer strong {
	font-size: 0.74rem;
}

.skins-container {
	padding: 1.2rem;
	background: rgba(12, 17, 27, 0.42);
}

.library-heading > span {
	color: rgba(148, 163, 184, 0.72);
	font-size: 0.7rem;
}

.skin-section + .skin-section {
	margin-top: 1.35rem;
	padding-top: 1.15rem;
	border-top: 1px solid rgba(255, 255, 255, 0.08);
}

.skin-card-grid {
	display: grid;
	grid-template-columns: repeat(auto-fill, minmax(9rem, 1fr));
	gap: 0.7rem;
	width: 100%;
	margin-top: 0.85rem;
}

.skin-card {
	aspect-ratio: 0.9;
	width: 100%;
	min-width: 0;
	box-sizing: border-box;
	border-radius: 0.78rem;
}

:deep(.skin-card) {
	overflow: hidden;
	border: 1px solid rgba(255, 255, 255, 0.08) !important;
	background: rgba(6, 10, 18, 0.72) !important;
	transition:
		transform 180ms var(--smooth),
		border-color 180ms ease !important;
}

:deep(.skin-card:hover) {
	transform: translateY(-2px);
	border-color: rgba(192, 132, 252, 0.45) !important;
}

.signin-panel {
	display: flex;
	min-height: 27rem;
	margin-top: 1rem;
	align-items: center;
	justify-content: center;
	padding: 2rem;
	border-top: 1px solid rgba(255, 255, 255, 0.14);
	background: rgba(12, 17, 27, 0.88);
}

.signin-panel > div {
	border: 1px solid transparent;
	background: rgba(13, 18, 29, 0.95);
}

@media (max-width: 1050px) {
	.skin-layout {
		grid-template-columns: 1fr;
	}
	.preview-panel {
		position: relative;
		top: 0;
		height: 37rem;
	}
}

@media (max-width: 1280px), (max-height: 820px) {
	.skin-studio {
		padding: 0.8rem 1rem 1rem;
	}
	.studio-hero {
		min-height: 5rem;
		gap: 1rem;
		padding: 0.8rem 1rem;
	}
	.studio-hero h1 {
		font-size: 2rem;
	}
	.studio-hero > div > p:last-child {
		margin-top: 0.35rem;
		font-size: 0.8rem;
	}
	.skin-layout {
		grid-template-columns: minmax(16rem, 0.86fr) minmax(0, 1.7fr);
		gap: 0.65rem;
		margin-top: 0.65rem;
	}
	.preview-panel {
		height: calc(100vh - 12rem);
		min-height: 22rem;
		padding: 0.8rem;
	}
	.preview-container {
		min-height: 12rem;
	}
	.skins-container {
		padding: 0.8rem;
	}
	.skin-card-grid {
		grid-template-columns: repeat(auto-fill, minmax(7rem, 1fr));
		gap: 0.5rem;
	}
}

@media (max-width: 1050px) {
	.skin-layout {
		grid-template-columns: minmax(0, 1fr);
	}
	.preview-panel {
		position: relative;
		top: 0;
		height: 23rem;
		min-height: 0;
	}
}

@media (min-width: 900px) and (max-width: 1280px), (min-width: 900px) and (max-height: 820px) {
	.skin-studio {
		display: flex;
		flex-direction: column;
		height: 100%;
		min-height: 0;
		overflow: hidden;
	}
	.studio-hero {
		flex: 0 0 auto;
	}
	.skin-layout {
		flex: 1 1 auto;
		min-height: 0;
		grid-template-columns: minmax(14rem, 0.8fr) minmax(0, 1.5fr);
		overflow: hidden;
	}
	.preview-panel {
		position: relative;
		top: 0;
		height: auto;
		min-height: 0;
	}
	.skins-container {
		min-height: 0;
		overflow-y: auto;
	}
}

@media (prefers-reduced-motion: no-preference) {
	.studio-hero,
	.preview-panel,
	.skins-container {
		animation: studio-enter 350ms var(--smooth) both;
	}
	.preview-panel {
		animation-delay: 60ms;
	}
	.skins-container {
		animation-delay: 100ms;
	}
}

@keyframes studio-enter {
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
