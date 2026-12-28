export function apiEnvironment(value: string) {
	try {
		const url = new URL(value)
		if (url.username || url.password) return 'foreign'
		if (url.origin === 'https://api.modrinth.com') return 'prod'
		if (url.origin === 'https://staging-api.modrinth.com') return 'staging'
		if (
			(url.protocol === 'http:' || url.protocol === 'https:') &&
			(url.hostname === 'localhost' || url.hostname === '127.0.0.1')
		) {
			return 'localhost'
		}
	} catch {
		return 'foreign'
	}
	return 'foreign'
}
