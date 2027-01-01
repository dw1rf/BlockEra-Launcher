type LibraryProfile = { name: string; game_version: string; groups?: string[] }
type PlayedWorld = { name: string; last_played?: string }

export function libraryMatches(profile: LibraryProfile, folder: string, query: string) {
	const haystack = [profile.name, profile.game_version, folder, ...(profile.groups ?? [])]
		.join(' ')
		.toLocaleLowerCase()
	return query
		.trim()
		.toLocaleLowerCase()
		.split(/\s+/)
		.every((word) => haystack.includes(word))
}

export function normalizedTags(text: string) {
	return [
		...new Set(
			text
				.split(',')
				.map((tag) => tag.trim().slice(0, 32))
				.filter(Boolean),
		),
	]
}

export function latestPlayedWorld<T extends PlayedWorld>(worlds: T[]): T | undefined {
	return worlds.reduce<T | undefined>((latest, world) => {
		const played = Date.parse(world.last_played ?? '')
		if (!Number.isFinite(played) || played <= 0) return latest
		return !latest || played > Date.parse(latest.last_played!) ? world : latest
	}, undefined)
}

export function libraryPlaytime(
	seconds: number,
	translate?: (key: string, values?: Record<string, string | number>) => string,
) {
	const minutes = Math.floor(Math.max(0, seconds || 0) / 60)
	if (minutes < 1 && seconds > 0)
		return translate?.('blockera.library.playtime-under-minute') ?? 'Меньше минуты'
	if (minutes < 60)
		return translate?.('blockera.library.playtime-minutes', { minutes }) ?? `${minutes} мин.`
	const hours = Math.floor(minutes / 60)
	const remainder = minutes % 60
	return (
		translate?.('blockera.library.playtime-hours', { hours, minutes: remainder }) ??
		`${hours} ч. ${remainder} мин.`
	)
}
