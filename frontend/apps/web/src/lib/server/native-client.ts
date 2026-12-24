/**
 * Whether a request comes from the Edutren phone app instead of a page in a browser.
 *
 * The app keeps its own tokens in the phone's secure storage, so they pass through the proxy
 * unchanged. The platform header alone is not proof: script on a page can send it too and would
 * then receive tokens that belong in HttpOnly cookies. Browsers add `Origin` or
 * `Sec-Fetch-Site` themselves and scripts cannot remove them; the app sends neither.
 */
export function isNativeApp(headers: Headers): boolean {
	const platform = headers.get("x-client-platform")?.toLowerCase();
	return (
		(platform === "android" || platform === "ios") &&
		!headers.has("origin") &&
		!headers.has("sec-fetch-site")
	);
}
