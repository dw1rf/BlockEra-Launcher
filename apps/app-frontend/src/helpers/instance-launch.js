/**
 * Do not consult cached UI state for a profile just selected by a double click.
 * A double click is idempotent while already running; only the primary button can stop.
 */
export async function executeInstalledInstanceAction(path, launchOnly, { processes, run, kill }) {
	const running = (await processes(path)).length > 0
	if (running) {
		if (launchOnly) return 'already-running'
		await kill(path)
		return 'stopped'
	}
	await run(path)
	return 'launched'
}
