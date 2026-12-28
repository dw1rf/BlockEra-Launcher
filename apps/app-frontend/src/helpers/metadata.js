import { invoke } from '@tauri-apps/api/core'

export async function get_horizon_versions() {
	return await invoke('plugin:metadata|metadata_get_horizon_versions')
}

/// Gets the game versions from daedalus
// Returns a VersionManifest
export async function get_game_versions() {
	return await invoke('plugin:metadata|metadata_get_game_versions')
}

// Gets the given loader versions from daedalus
// Returns Manifest
export async function get_loader_versions(loader) {
	return await invoke('plugin:metadata|metadata_get_loader_versions', { loader })
}

export function getQuiltLoaders(manifest, gameVersion) {
	const game = manifest.gameVersions.find((item) => item.id === gameVersion)
	if (!game?.versionGroup) return manifest.gameVersions[0]?.loaders ?? []
	return manifest.versionGroups?.find((group) => group.id === game.versionGroup)?.loaders ?? []
}
