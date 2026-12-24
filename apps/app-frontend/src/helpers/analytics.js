// BlockEra does not send analytics. Keep these local no-ops so inherited
// callers remain compatible without changing installation or profile flows.
export const initAnalytics = () => {}
export const debugAnalytics = () => {}
export const optOutAnalytics = () => {}
export const optInAnalytics = () => {}

export const trackEvent = (eventName, properties) => {
	void eventName
	void properties
}
