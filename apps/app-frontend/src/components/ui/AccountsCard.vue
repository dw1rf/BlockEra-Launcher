<template>
	<button
		v-if="mode !== 'isolated'"
		ref="button"
		type="button"
		class="account-trigger"
		:class="{ expanded: mode === 'expanded' }"
		:aria-expanded="showCard"
		:aria-label="$t('blockera.localized.ru.210695157dfe')"
		@click="toggleMenu"
	>
		<Avatar
			size="36px"
			:src="
				selectedAccount ? avatarUrl : 'https://launcher-files.modrinth.com/assets/steve_head.png'
			"
		/>
		<div class="account-trigger-copy">
			<strong>
				<component
					:is="getAccountType(selectedAccount)"
					v-if="selectedAccount"
					class="vector-icon"
				/>
				{{
					selectedAccount ? selectedAccount.profile.name : $t('blockera.localized.ru.47a31a6fe82c')
				}}
			</strong>
			<span>{{
				selectedAccount ? $t('blockera.ui.11c5a1b8fd12') : $t('blockera.localized.ru.926eefca4d1c')
			}}</span>
		</div>
		<DropdownIcon class="account-trigger-chevron" :class="{ open: showCard }" />
	</button>
	<Teleport to="body">
		<transition name="account-popover">
			<div
				v-if="showCard && mode !== 'isolated'"
				ref="card"
				class="account-popover"
				:style="popoverStyle"
				role="menu"
			>
				<div class="account-popover-heading">
					<div>
						<span>{{ $t('blockera.localized.ru.c855e88a5aa8') }}</span
						><strong>{{ $t('blockera.localized.ru.599445ea12a4') }}</strong>
					</div>
					<span class="account-count">{{ accounts.length }}</span>
				</div>
				<button
					v-for="account in accounts"
					:key="account.profile.id"
					type="button"
					class="account-choice"
					role="menuitem"
					:class="{ active: account.profile.id === selectedAccount?.profile.id }"
					@click="selectAndClose(account)"
				>
					<Avatar :src="getAccountAvatarUrl(account)" size="36px" />
					<span
						><strong>{{ account.profile.name }}</strong
						><small>{{ $t('blockera.localized.ru.30c2f62aaea7') }}</small></span
					>
					<span class="account-check">{{
						account.profile.id === selectedAccount?.profile.id ? '✓' : ''
					}}</span>
				</button>
				<div v-if="accounts.length === 0" class="account-empty">
					<strong>{{ $t('blockera.ui.ea50217c903c') }}</strong>
					<span>{{ $t('blockera.localized.ru.f94c2ea866df') }}</span>
				</div>
				<button type="button" class="manage-accounts" @click.stop="showAccountManager">
					{{ $t('blockera.ui.f360b84e2ce2') }}
					<DropdownIcon />
				</button>
			</div>
		</transition>
	</Teleport>
	<Teleport to="body">
		<ModalWrapper
			ref="accountManagerModal"
			class="account-manager-modal"
			:header="$t('blockera.localized.ru.5bb53759d7e2')"
		>
			<div class="account-manager-body">
				<div class="account-manager-intro">
					<span>{{ $t('blockera.localized.ru.27b23b52f5a5') }}</span>
					<h2>{{ $t('blockera.ui.c4e348afa8f2') }}</h2>
					<p>{{ $t('blockera.localized.ru.a8081c159f19') }}</p>
				</div>
				<div class="account-provider-grid">
					<button type="button" :disabled="microsoftLoginDisabled" @click="login()">
						<MicrosoftIcon v-if="!microsoftLoginDisabled" /><SpinnerIcon
							v-else
							class="animate-spin"
						/>
						<span
							><strong>Microsoft</strong><small>{{ $t('blockera.ui.f1abbaf60748') }}</small></span
						>
					</button>
					<button type="button" @click="showOfflineLoginModal()">
						<OfflineIcon /><span
							><strong>{{ $t('blockera.localized.ru.aba1153e3374') }}</strong
							><small>{{ $t('blockera.ui.9cb46625360a') }}</small></span
						>
					</button>
					<button type="button" :disabled="elyByLoginDisabled" @click="showElyByLoginModal()">
						<ElyByIcon v-if="!elyByLoginDisabled" /><SpinnerIcon v-else class="animate-spin" />
						<span
							><strong>Ely.by</strong
							><small>{{ $t('blockera.localized.ru.4a95fe4e1468') }}</small></span
						>
					</button>
				</div>
				<div v-if="accounts.length" class="managed-account-list">
					<div v-for="account in accounts" :key="account.profile.id" class="managed-account-row">
						<button type="button" class="managed-account-select" @click="setAccount(account)">
							<Avatar :src="getAccountAvatarUrl(account)" size="40px" />
							<span
								><strong>{{ account.profile.name }}</strong
								><small>{{
									account.profile.id === selectedAccount?.profile.id
										? $t('blockera.localized.ru.cadfcb033ff5')
										: $t('blockera.localized.ru.47a31a6fe82c')
								}}</small></span
							>
						</button>
						<button
							type="button"
							class="managed-account-delete"
							:aria-label="$t('blockera.localized.ru.0e42e93d21a2')"
							@click="logout(account.profile.id)"
						>
							<TrashIcon />
						</button>
					</div>
				</div>
			</div>
		</ModalWrapper>
		<ModalWrapper
			ref="requestElyByTwoFactorCodeModal"
			class="modal"
			:header="$t('blockera.localized.ru.b896ce99fd03')"
		>
			<div class="flex flex-col gap-4 px-6 py-5">
				<label class="label" for="elyby-two-factor">{{
					$t('blockera.localized.ru.e05769221f0d')
				}}</label>
				<input
					id="elyby-two-factor"
					v-model="elyByTwoFactorCode"
					type="text"
					:placeholder="$t('blockera.localized.ru.f0d9bace6b5e')"
					class="input"
					:aria-invalid="!!elyByErrors.twoFactorCode"
					aria-describedby="elyby-two-factor-error"
				/>
				<p v-if="elyByErrors.twoFactorCode" id="elyby-two-factor-error" class="field-error">
					{{ elyByErrors.twoFactorCode }}
				</p>
				<p v-if="elyByErrors.form" class="field-error" role="alert">{{ elyByErrors.form }}</p>
				<div class="mt-6 ml-auto">
					<Button
						:disabled="elyByLoginDisabled"
						color="primary"
						class="continue-button"
						@click="addElyByProfile()"
					>
						{{ $t('blockera.ui.2e02623966f9') }}
					</Button>
				</div>
			</div>
		</ModalWrapper>
		<ModalWrapper
			ref="addElyByModal"
			class="modal"
			:header="$t('blockera.localized.ru.fea2fc419f84')"
		>
			<div class="flex flex-col gap-4 px-6 py-5">
				<label class="label" for="elyby-login">{{
					$t('blockera.localized.ru.cc6837c94e6a')
				}}</label>
				<input
					id="elyby-login"
					v-model="elyByLogin"
					type="text"
					:placeholder="$t('blockera.localized.ru.67077ece715a')"
					class="input"
					:aria-invalid="!!elyByErrors.login"
					aria-describedby="elyby-login-error"
				/>
				<p v-if="elyByErrors.login" id="elyby-login-error" class="field-error">
					{{ elyByErrors.login }}
				</p>
				<label class="label" for="elyby-password">{{
					$t('blockera.localized.ru.14f7c63cc128')
				}}</label>
				<input
					id="elyby-password"
					v-model="elyByPassword"
					type="password"
					:placeholder="$t('blockera.localized.ru.b094fa972444')"
					class="input"
					:aria-invalid="!!elyByErrors.password"
					aria-describedby="elyby-password-error"
				/>
				<p v-if="elyByErrors.password" id="elyby-password-error" class="field-error">
					{{ elyByErrors.password }}
				</p>
				<p v-if="elyByErrors.form" class="field-error" role="alert">{{ elyByErrors.form }}</p>
				<div class="mt-6 ml-auto">
					<Button
						:disabled="elyByLoginDisabled"
						color="primary"
						class="continue-button"
						@click="addElyByProfile()"
					>
						{{ $t('blockera.ui.ada2e9e96fa9') }}
					</Button>
				</div>
			</div>
		</ModalWrapper>
		<ModalWrapper
			ref="addOfflineModal"
			class="modal"
			:header="$t('blockera.localized.ru.85c44f2c15b4')"
		>
			<div class="flex flex-col gap-4 px-6 py-5">
				<label class="label">{{ $t('blockera.localized.ru.a321a0b4d357') }}</label>
				<input
					v-model="offlinePlayerName"
					type="text"
					:placeholder="$t('blockera.localized.ru.064bc8a5e5dc')"
					class="input"
				/>
				<div class="mt-6 ml-auto">
					<Button icon-only color="primary" class="continue-button" @click="addOfflineProfile()">
						{{ $t('blockera.ui.61cc55aa0453') }}
					</Button>
				</div>
			</div>
		</ModalWrapper>
		<ModalWrapper
			ref="authenticationElyByErrorModal"
			class="modal"
			:header="$t('blockera.ui.eacd1a78acf7')"
		>
			<div class="flex flex-col gap-4 px-6 py-5">
				<label class="text-base font-medium text-red-700">
					{{ $t('blockera.ui.4616cb5e5445') }}
				</label>

				<div class="mt-6 ml-auto">
					<Button color="primary" class="retry-button" @click="retryAddElyByProfile">
						{{ $t('blockera.ui.042c862e4467') }}
					</Button>
				</div>
			</div>
		</ModalWrapper>
		<ModalWrapper ref="inputElyByErrorModal" class="modal" :header="$t('blockera.ui.88644fc91d5a')">
			<div class="flex flex-col gap-4 px-6 py-5">
				<label class="text-base font-medium text-red-700">
					{{ $t('blockera.ui.abf3397267cb') }}
				</label>

				<ul class="list-disc list-inside text-sm space-y-1">
					<li>{{ $t('blockera.ui.1ff7356d08d9') }}</li>
					<li>{{ $t('blockera.ui.b452f5d3d23b') }}</li>
				</ul>

				<div class="mt-6 ml-auto">
					<Button color="primary" class="retry-button" @click="retryAddElyByProfile">
						{{ $t('blockera.ui.042c862e4467') }}
					</Button>
				</div>
			</div>
		</ModalWrapper>
		<ModalWrapper
			ref="inputOfflineErrorModal"
			class="modal"
			:header="$t('blockera.ui.e985fea7bf7e')"
		>
			<div class="flex flex-col gap-4 px-6 py-5">
				<label class="text-base font-medium text-red-700">
					{{ $t('blockera.ui.4df2b5c61229') }}
				</label>

				<ul class="list-disc list-inside text-sm space-y-1">
					<li>{{ $t('blockera.ui.785abfa6f8b4') }}</li>
					<li>
						{{ $t('blockera.ui.77db5cb326a2') }} {{ minOfflinePlayerNameLength }}
						{{ $t('blockera.ui.b06ed46f727b') }} {{ maxOfflinePlayerNameLength }}
						{{ $t('blockera.ui.a5cec9ea22e0') }}
					</li>
					<li>{{ $t('blockera.ui.b7831c917e2d') }}{{ nameExp }}`</li>
				</ul>

				<div class="mt-6 ml-auto">
					<Button color="primary" class="retry-button" @click="retryAddOfflineProfile">
						{{ $t('blockera.ui.042c862e4467') }}
					</Button>
				</div>
			</div>
		</ModalWrapper>
		<ModalWrapper ref="unexpectedErrorModal" class="modal" :header="$t('blockera.ui.ae312bc773a3')">
			<div class="modal-body">
				<label class="label">{{ $t('blockera.ui.8de506289d6f') }}</label>
			</div>
		</ModalWrapper>
	</Teleport>
</template>

<script setup>
import { launcherMessage } from '@/helpers/launcher-language'
import {
	DropdownIcon,
	ElyByIcon,
	MicrosoftIcon,
	OfflineIcon,
	SpinnerIcon,
	TrashIcon,
} from '@modrinth/assets'
import { Avatar, Button, injectNotificationManager } from '@modrinth/ui'
import { computed, nextTick, onBeforeUnmount, onMounted, onUnmounted, ref } from 'vue'

import ModalWrapper from '@/components/ui/modal/ModalWrapper.vue'
import { trackEvent } from '@/helpers/analytics'
import {
	elyby_auth_authenticate,
	elyby_login,
	get_default_user,
	login as login_flow,
	offline_login,
	remove_user,
	set_default_user,
	users,
} from '@/helpers/auth'
import { process_listener } from '@/helpers/events'
import { getPlayerHeadUrl } from '@/helpers/rendering/batch-skin-renderer.ts'
import { get_available_skins } from '@/helpers/skins'
import { handleSevereError } from '@/store/error.js'

const { handleError } = injectNotificationManager()

defineProps({
	mode: {
		type: String,
		required: true,
		default: 'normal',
	},
})

const emit = defineEmits(['change'])

const accounts = ref({})
const microsoftLoginDisabled = ref(false)
const elyByLoginDisabled = ref(false)
const defaultUser = ref()

// This code is modified by AstralRinth
const clientToken = 'blockera-launcher'
const addOfflineModal = ref(null)
const addElyByModal = ref(null)
const requestElyByTwoFactorCodeModal = ref(null)
const authenticationElyByErrorModal = ref(null)
const inputElyByErrorModal = ref(null)
const inputOfflineErrorModal = ref(null)
const unexpectedErrorModal = ref(null)
const offlinePlayerName = ref('')
const elyByLogin = ref('')
const elyByPassword = ref('')
const elyByTwoFactorCode = ref('')
const elyByErrors = ref({ login: '', password: '', twoFactorCode: '', form: '' })
const minOfflinePlayerNameLength = 3
const maxOfflinePlayerNameLength = 20
const nameExp = 'a-zA-Z0-9_'
const nameRegex = new RegExp(`^[${nameExp}]+$`)

// This code is modified by AstralRinth
function getAccountType(account) {
	switch (account.account_type) {
		case 'microsoft':
			return MicrosoftIcon
		case 'pirate':
			return OfflineIcon
		case 'elyby':
			return ElyByIcon
	}
}

// This code is modified by AstralRinth
function showOfflineLoginModal() {
	switchModal(accountManagerModal, addOfflineModal)
}

// This code is modified by AstralRinth
function showElyByLoginModal() {
	elyByTwoFactorCode.value = ''
	requestElyByTwoFactorCodeModal.value?.hide()
	switchModal(accountManagerModal, addElyByModal)
}

function switchModal(from, to) {
	from.value?.hide()
	nextTick(() => requestAnimationFrame(() => to.value?.show()))
}

// This code is modified by AstralRinth
function retryAddOfflineProfile() {
	inputOfflineErrorModal.value?.hide()
	clearOfflineFields()
	showOfflineLoginModal()
}

// This code is modified by AstralRinth
function retryAddElyByProfile() {
	authenticationElyByErrorModal.value?.hide()
	inputElyByErrorModal.value?.hide()
	elyByLoginDisabled.value = false
	showElyByLoginModal()
}

// This code is modified by AstralRinth
function clearElyByFields() {
	elyByLogin.value = ''
	elyByPassword.value = ''
	elyByTwoFactorCode.value = ''
}

// This code is modified by AstralRinth
function clearOfflineFields() {
	offlinePlayerName.value = ''
}

// This code is modified by AstralRinth
async function addOfflineProfile() {
	const name = offlinePlayerName.value.trim()
	const isValidName =
		nameRegex.test(name) &&
		name.length >= minOfflinePlayerNameLength &&
		name.length <= maxOfflinePlayerNameLength

	if (!isValidName) {
		addOfflineModal.value?.hide()
		inputOfflineErrorModal.value?.show()
		clearOfflineFields()
		return
	}

	try {
		const result = await offline_login(name)

		addOfflineModal.value?.hide()

		if (result) {
			await setAccount(result)
			await refreshValues()
		} else {
			unexpectedErrorModal.value?.show()
		}
	} catch (error) {
		handleError(error)
		unexpectedErrorModal.value?.show()
	} finally {
		clearOfflineFields()
	}
}

// This code is modified by AstralRinth
async function addElyByProfile() {
	const login = elyByLogin.value.trim()
	let password = elyByPassword.value.trim()
	const twoFactorCode = elyByTwoFactorCode.value.trim()
	elyByErrors.value = { login: '', password: '', twoFactorCode: '', form: '' }
	if (!login) elyByErrors.value.login = launcherMessage('blockera.ui.final.2c4c936789ed')
	else if (login.includes('@') && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(login))
		elyByErrors.value.login = launcherMessage('blockera.ui.final.43e4723f9e37')
	if (!password) elyByErrors.value.password = launcherMessage('blockera.ui.final.558e73fab38a')
	const requestingTwoFactor = requestElyByTwoFactorCodeModal.value?.isOpen
	if ((requestingTwoFactor || twoFactorCode) && !/^\d{6}$/.test(twoFactorCode))
		elyByErrors.value.twoFactorCode = launcherMessage('blockera.ui.final.6b825b6a99df')
	if (Object.values(elyByErrors.value).some(Boolean)) return

	elyByLoginDisabled.value = true
	if (password && twoFactorCode) {
		password = `${password}:${twoFactorCode}`
	}

	try {
		const raw_result = await elyby_auth_authenticate(login, password, clientToken)

		const json_data = JSON.parse(raw_result)

		if (!json_data.accessToken) {
			if (
				json_data.error === 'ForbiddenOperationException' &&
				json_data.errorMessage?.includes('two factor')
			) {
				if (requestingTwoFactor) {
					elyByErrors.value.twoFactorCode = launcherMessage('blockera.ui.final.f07da0efcaaf')
				} else {
					switchModal(addElyByModal, requestElyByTwoFactorCodeModal)
				}
				return
			}

			if (requestingTwoFactor) {
				elyByErrors.value.twoFactorCode =
					json_data.errorMessage || launcherMessage('blockera.ui.final.bda1936b192c')
				return
			}
			elyByErrors.value.form =
				json_data.errorMessage || launcherMessage('blockera.ui.final.772802c8077f')
			return
		}

		const accessToken = json_data.accessToken
		const selectedProfileId = convertRawStringToUUIDv4(json_data.selectedProfile.id)
		const selectedProfileName = json_data.selectedProfile.name

		const result = await elyby_login(selectedProfileId, selectedProfileName, accessToken)

		addElyByModal.value?.hide()
		requestElyByTwoFactorCodeModal.value?.hide()

		clearElyByFields()

		await setAccount(result)
		await refreshValues()
	} catch (err) {
		handleError(err)
		elyByErrors.value.form =
			err instanceof Error ? err.message : launcherMessage('blockera.ui.final.3e7de22aed3c')
	} finally {
		elyByLoginDisabled.value = false
	}
}

// This code is modified by AstralRinth
function convertRawStringToUUIDv4(rawId) {
	if (rawId.length !== 32) {
		console.warn('Invalid UUID string:', rawId)
		return rawId
	}
	return `${rawId.slice(0, 8)}-${rawId.slice(8, 12)}-${rawId.slice(12, 16)}-${rawId.slice(16, 20)}-${rawId.slice(20)}`
}

const equippedSkin = ref(null)
const equippedSkinUserId = ref(null)
const headUrlCache = ref(new Map())
let skinRequestId = 0

async function refreshEquippedSkin(userId) {
	const requestId = ++skinRequestId
	equippedSkin.value = null
	equippedSkinUserId.value = null
	if (!userId) return

	try {
		const skins = await get_available_skins()
		if (requestId !== skinRequestId || defaultUser.value !== userId) return

		equippedSkin.value = skins.find((skin) => skin.is_equipped) ?? null
		equippedSkinUserId.value = equippedSkin.value ? userId : null

		if (equippedSkin.value) {
			try {
				const headUrl = await getPlayerHeadUrl(equippedSkin.value)
				if (requestId === skinRequestId && defaultUser.value === userId) {
					headUrlCache.value.set(equippedSkin.value.texture_key, headUrl)
				}
			} catch (error) {
				console.warn('Failed to get head render for equipped skin:', error)
			}
		}
	} catch {
		if (requestId === skinRequestId) {
			equippedSkin.value = null
			equippedSkinUserId.value = null
		}
	}
}

async function refreshValues() {
	defaultUser.value = await get_default_user().catch(handleError)
	accounts.value = await users().catch(handleError)
	await refreshEquippedSkin(defaultUser.value)
}

function setLoginDisabled(value) {
	microsoftLoginDisabled.value = value
}

defineExpose({
	refreshValues,
	setLoginDisabled,
	microsoftLoginDisabled,
	showAccountManager,
})
await refreshValues()

const avatarUrl = computed(() => {
	if (
		equippedSkinUserId.value === selectedAccount.value?.profile?.id &&
		equippedSkin.value?.texture_key
	) {
		const cachedUrl = headUrlCache.value.get(equippedSkin.value.texture_key)
		if (cachedUrl) {
			return cachedUrl
		}
		return `https://mc-heads.net/avatar/${equippedSkin.value.texture_key}/128`
	}
	if (selectedAccount.value?.profile?.id) {
		return `https://mc-heads.net/avatar/${selectedAccount.value.profile.id}/128`
	}
	return 'https://launcher-files.modrinth.com/assets/steve_head.png'
})

function getAccountAvatarUrl(account) {
	if (account.profile.id === equippedSkinUserId.value && equippedSkin.value?.texture_key) {
		const cachedUrl = headUrlCache.value.get(equippedSkin.value.texture_key)
		if (cachedUrl) {
			return cachedUrl
		}
	}
	return `https://mc-heads.net/avatar/${account.profile.id}/128`
}

const selectedAccount = computed(() =>
	accounts.value.find((account) => account.profile.id === defaultUser.value),
)

async function setAccount(account) {
	if (account.profile.id === defaultUser.value) return

	defaultUser.value = account.profile.id
	equippedSkin.value = null
	equippedSkinUserId.value = null
	await set_default_user(account.profile.id).catch(handleError)
	await refreshEquippedSkin(account.profile.id)
	emit('change', selectedAccount.value?.account_type)
}

async function login() {
	microsoftLoginDisabled.value = true
	const loggedIn = await login_flow().catch(handleSevereError)

	if (loggedIn) {
		await setAccount(loggedIn)
		await refreshValues()
	}

	trackEvent('AccountLogIn')
	microsoftLoginDisabled.value = false
}

const logout = async (id) => {
	const account = accounts.value.find((entry) => entry.profile.id === id)
	if (
		!window.confirm(
			launcherMessage('blockera.ui.final.12acff431893', { name: account?.profile.name ?? '' }),
		)
	)
		return
	await remove_user(id).catch(handleError)
	await refreshValues()
	if (!selectedAccount.value && accounts.value.length > 0) {
		await setAccount(accounts.value[0])
		await refreshValues()
	} else {
		emit('change', selectedAccount.value?.account_type)
	}
	trackEvent('AccountLogOut')
}

const showCard = ref(false)
const card = ref(null)
const button = ref(null)
const accountManagerModal = ref(null)
const popoverStyle = ref({})

function updatePopoverPosition() {
	if (!button.value) return
	const rect = button.value.getBoundingClientRect()
	const width = Math.min(340, window.innerWidth - 24)
	const left = Math.max(12, Math.min(rect.right - width, window.innerWidth - width - 12))
	const top = Math.min(rect.bottom + 10, window.innerHeight - 120)
	popoverStyle.value = {
		width: `${width}px`,
		left: `${left}px`,
		top: `${top}px`,
	}
}

async function selectAndClose(account) {
	await setAccount(account)
	showCard.value = false
}

async function showAccountManager() {
	showCard.value = false
	await nextTick()
	requestAnimationFrame(() => accountManagerModal.value?.show())
}

function handleKeydown(event) {
	if (event.key === 'Escape') showCard.value = false
}

const handleClickOutside = (event) => {
	const elements = document.elementsFromPoint(event.clientX, event.clientY)
	if (
		card.value &&
		card.value !== event.target &&
		!elements.includes(card.value) &&
		button.value &&
		!button.value.contains(event.target)
	) {
		toggleMenu(false)
	}
}

function toggleMenu(override = true) {
	if (showCard.value || !override) {
		showCard.value = false
	} else {
		updatePopoverPosition()
		showCard.value = true
	}
}

const unlisten = await process_listener(async (e) => {
	if (e.event === 'launched') {
		await refreshValues()
	}
})

onMounted(() => {
	emit('change', selectedAccount.value?.account_type)
	window.addEventListener('click', handleClickOutside)
	window.addEventListener('keydown', handleKeydown)
	window.addEventListener('resize', updatePopoverPosition)
})

onBeforeUnmount(() => {
	window.removeEventListener('click', handleClickOutside)
	window.removeEventListener('keydown', handleKeydown)
	window.removeEventListener('resize', updatePopoverPosition)
})

onUnmounted(() => {
	unlisten()
})
</script>

<style scoped lang="scss">
.field-error {
	margin: -0.5rem 0 0;
	color: var(--blockera-danger, #ff8da8);
	font-size: 0.78rem;
}

input[aria-invalid='true'] {
	outline: 2px solid var(--blockera-danger, #ff8da8);
}
.account-trigger {
	min-width: 220px;
	max-width: 270px;
	height: 58px;
	padding: 8px 12px;
	display: flex;
	align-items: center;
	gap: 10px;
	color: #f8f6ff;
	background: transparent;
	border: 1px solid transparent;
	border-radius: 9px;
	cursor: pointer;
	box-shadow: none;
	transition:
		border-color 180ms ease,
		background 180ms ease,
		transform 180ms ease;

	&:hover {
		background: rgba(255, 255, 255, 0.05);
	}

	&:active {
		transform: scale(0.985);
	}
}

.account-trigger-copy {
	min-width: 0;
	flex: 1;
	display: flex;
	flex-direction: column;
	align-items: flex-start;

	strong,
	span {
		max-width: 100%;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	strong {
		font-size: 14px;
	}
	span {
		color: #a8adba;
		font-size: 11px;
		margin-top: 2px;
	}
}

.account-trigger-chevron {
	width: 18px;
	height: 18px;
	transition: transform 180ms ease;
	&.open {
		transform: rotate(180deg);
	}
}

.account-popover {
	position: fixed;
	z-index: 10000;
	box-sizing: border-box;
	display: flex;
	flex-direction: column;
	gap: 7px;
	max-height: min(520px, calc(100vh - 90px));
	overflow: auto;
	padding: 12px;
	color: #f8f6ff;
	background: rgba(12, 14, 23, 0.98);
	border: 1px solid rgba(176, 97, 255, 0.3);
	border-radius: 18px;
	box-shadow:
		0 24px 70px rgba(0, 0, 0, 0.55),
		0 0 36px rgba(122, 46, 230, 0.12);
	backdrop-filter: blur(24px);
}

.account-popover-heading {
	display: flex;
	align-items: center;
	justify-content: space-between;
	padding: 5px 5px 9px;

	div {
		display: flex;
		flex-direction: column;
	}
	span {
		color: #bb78ff;
		font-size: 10px;
		font-weight: 800;
		letter-spacing: 0.12em;
	}
	strong {
		margin-top: 2px;
		font-size: 15px;
	}
	.account-count {
		min-width: 25px;
		padding: 5px 7px;
		text-align: center;
		background: rgba(139, 65, 229, 0.2);
		border-radius: 9px;
	}
}

.account-choice,
.manage-accounts,
.account-provider-grid button,
.managed-account-select,
.managed-account-delete {
	font: inherit;
	color: inherit;
	border: 0;
	cursor: pointer;
}

.account-choice {
	width: 100%;
	padding: 9px;
	display: flex;
	align-items: center;
	gap: 10px;
	text-align: left;
	background: rgba(255, 255, 255, 0.035);
	border: 1px solid transparent;
	border-radius: 12px;
	transition:
		background 160ms ease,
		border-color 160ms ease;

	&:hover {
		background: rgba(157, 82, 237, 0.12);
	}
	&.active {
		background: rgba(143, 64, 232, 0.16);
		border-color: rgba(184, 108, 255, 0.36);
	}
	> span:nth-child(2) {
		min-width: 0;
		flex: 1;
		display: flex;
		flex-direction: column;
	}
	strong,
	small {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	small {
		margin-top: 2px;
		color: #9da2b0;
		font-size: 11px;
	}
}

.account-check {
	color: #c77dff;
	font-size: 17px;
	font-weight: 900;
}
.account-empty {
	padding: 15px 10px;
	display: flex;
	flex-direction: column;
	gap: 4px;
	color: #aeb2bf;
	font-size: 12px;
}
.account-empty strong {
	color: #f8f6ff;
	font-size: 14px;
}

.manage-accounts {
	margin-top: 4px;
	padding: 11px 12px;
	display: flex;
	align-items: center;
	justify-content: space-between;
	color: #d7afff;
	background: linear-gradient(135deg, rgba(114, 45, 211, 0.22), rgba(161, 72, 244, 0.12));
	border: 1px solid rgba(174, 94, 255, 0.28);
	border-radius: 12px;
	font-weight: 750;
	&:hover {
		background: linear-gradient(135deg, rgba(132, 52, 235, 0.34), rgba(178, 84, 255, 0.18));
	}
	svg {
		width: 16px;
		transform: rotate(-90deg);
	}
}

.account-manager-body {
	min-width: min(680px, calc(100vw - 64px));
	padding: 24px;
	color: #f8f6ff;
}
.account-manager-intro span {
	color: #bd76ff;
	font-size: 11px;
	font-weight: 800;
	letter-spacing: 0.12em;
}
.account-manager-intro h2 {
	margin: 5px 0;
	font-size: 26px;
}
.account-manager-intro p {
	margin: 0;
	color: #aeb2bf;
}
.account-provider-grid {
	margin: 20px 0;
	display: grid;
	grid-template-columns: repeat(3, 1fr);
	gap: 10px;
}
.account-provider-grid button {
	padding: 15px;
	display: flex;
	align-items: center;
	gap: 11px;
	text-align: left;
	background: rgba(255, 255, 255, 0.035);
	border: 1px solid rgba(255, 255, 255, 0.08);
	border-radius: 14px;
	transition:
		border-color 160ms ease,
		transform 160ms ease;
	&:hover {
		border-color: rgba(185, 104, 255, 0.45);
		transform: translateY(-1px);
	}
	&:disabled {
		opacity: 0.55;
		cursor: wait;
	}
	svg {
		width: 28px;
		height: 28px;
	}
	span {
		min-width: 0;
		display: flex;
		flex-direction: column;
	}
	small {
		margin-top: 3px;
		color: #969cab;
		font-size: 11px;
	}
}

.managed-account-list {
	display: flex;
	flex-direction: column;
	gap: 8px;
}
.managed-account-row {
	display: flex;
	gap: 8px;
}
.managed-account-select {
	flex: 1;
	padding: 10px;
	display: flex;
	align-items: center;
	gap: 11px;
	text-align: left;
	background: rgba(255, 255, 255, 0.035);
	border-radius: 13px;
}
.managed-account-select span {
	display: flex;
	flex-direction: column;
}
.managed-account-select small {
	margin-top: 2px;
	color: #9da2b0;
}
.managed-account-delete {
	width: 44px;
	display: grid;
	place-items: center;
	color: #ff809f;
	background: rgba(255, 73, 116, 0.08);
	border-radius: 13px;
}
.managed-account-delete svg {
	width: 18px;
}

.account-popover-enter-active,
.account-popover-leave-active {
	transition:
		opacity 170ms ease,
		transform 170ms ease;
}
.account-popover-enter-from,
.account-popover-leave-to {
	opacity: 0;
	transform: translateY(-8px) scale(0.98);
}

@media (max-width: 1050px) {
	.account-trigger {
		min-width: 56px;
		width: 56px;
		padding: 8px;
	}
	.account-trigger-copy,
	.account-trigger-chevron {
		display: none;
	}
	.account-provider-grid {
		grid-template-columns: 1fr;
	}
}

@media (prefers-reduced-motion: reduce) {
	.account-trigger,
	.account-trigger-chevron,
	.account-popover-enter-active,
	.account-popover-leave-active,
	.account-provider-grid button {
		transition-duration: 1ms !important;
	}
}

.selected {
	background: var(--color-brand-highlight);
	border-radius: var(--radius-lg);
	color: var(--color-contrast);
	gap: 1rem;
}

.login-section {
	background: var(--color-bg);
	border-radius: var(--radius-lg);
	gap: 1rem;
}

.vector-icon {
	width: 12px;
	height: 12px;
}

.account {
	width: max-content;
	display: flex;
	align-items: center;
	text-align: left;
	padding: 0.5rem 1rem;

	h4,
	p {
		margin: 0;
	}
}

.account-card {
	position: fixed;
	display: flex;
	flex-direction: column;
	margin-top: 0.5rem;
	right: 2rem;
	z-index: 11;
	gap: 0.5rem;
	padding: 1rem;
	border: 1px solid var(--color-divider);
	width: max-content;
	user-select: none;
	-ms-user-select: none;
	-webkit-user-select: none;
	max-height: calc(100vh - 300px);
	overflow-y: auto;

	&::-webkit-scrollbar-track {
		border-top-right-radius: 1rem;
		border-bottom-right-radius: 1rem;
	}

	&::-webkit-scrollbar {
		border-top-right-radius: 1rem;
		border-bottom-right-radius: 1rem;
	}

	&.hidden {
		display: none;
	}

	&.expanded {
		left: 13.5rem;
	}

	&.isolated {
		position: relative;
		left: 0;
		top: 0;
	}
}

.accounts-title {
	font-size: 1.2rem;
	font-weight: bolder;
}

.centered {
	display: flex;
	gap: 1rem;
	margin: auto;
}

.account-group {
	width: 100%;
	display: flex;
	flex-direction: column;
	gap: 0.5rem;
}

.option {
	width: calc(100% - 2.25rem);
	background: var(--color-raised-bg);
	color: var(--color-base);
	box-shadow: none;

	img {
		margin-right: 0.5rem;
	}
}

.icon {
	--size: 1.5rem !important;
}

.account-row {
	display: flex;
	flex-direction: row;
	gap: 0.5rem;
	vertical-align: center;
	justify-content: space-between;
	padding-right: 1rem;
}

.fade-enter-active,
.fade-leave-active {
	transition:
		opacity 0.25s ease,
		translate 0.25s ease,
		scale 0.25s ease;
}

.fade-enter-from,
.fade-leave-to {
	opacity: 0;
	translate: 0 -2rem;
	scale: 0.9;
}

.avatar-button {
	display: flex;
	align-items: center;
	gap: 0.5rem;
	color: var(--color-base);
	background-color: var(--color-button-bg);
	border-radius: var(--radius-md);
	width: 100%;
	padding: 0.5rem 0.75rem;
	text-align: left;

	&.expanded {
		border: 1px solid var(--color-divider);
		padding: 1rem;
	}
}

.avatar-text {
	margin: auto 0 auto 0.25rem;
	display: flex;
	flex-direction: column;
}

.text {
	width: 6rem;
	white-space: nowrap;
	overflow: hidden;
	text-overflow: ellipsis;
}

.accounts-text {
	display: flex;
	align-items: center;
	gap: 0.25rem;
	margin: 0;
}

.qr-code {
	background-color: white !important;
	border-radius: var(--radius-md);
}

.modal-body {
	display: flex;
	flex-direction: row;
	gap: var(--gap-lg);
	align-items: center;
	padding: var(--gap-xl);

	.modal-text {
		display: flex;
		flex-direction: column;
		gap: var(--gap-sm);
		width: 100%;

		h2,
		p {
			margin: 0;
		}

		.code-text {
			display: flex;
			flex-direction: row;
			gap: var(--gap-xs);
			align-items: center;

			.code {
				background-color: var(--color-bg);
				border-radius: var(--radius-md);
				border: solid 1px var(--color-button-bg);
				font-family: var(--mono-font);
				letter-spacing: var(--gap-md);
				color: var(--color-contrast);
				font-size: 2rem;
				font-weight: bold;
				padding: var(--gap-sm) 0 var(--gap-sm) var(--gap-md);
			}

			.btn {
				width: 2.5rem;
				height: 2.5rem;
			}
		}
	}
}

.button-row {
	display: flex;
	flex-direction: row;
}

.modal {
	position: absolute;
}

.code {
	color: var(--color-brand);
	padding: 0.05rem 0.1rem;
	// row not column
	display: flex;

	.card {
		background: var(--color-base);
		color: var(--color-contrast);
		padding: 0.5rem 1rem;
	}
}
</style>
