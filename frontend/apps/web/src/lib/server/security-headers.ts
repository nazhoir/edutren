// Security headers for every web response (F1.05). CSP is set by SvelteKit through
// `csp` in vite.config.ts (a nonce per request), not here. The HSTS,
// Permissions-Policy, and other values match the API gateway
// (`bins/edutren-server/src/main.rs::apply_security_headers`). Browsers
// ignore HSTS received over HTTP, so it is safe to send in dev.
export const SECURITY_HEADERS: Readonly<Record<string, string>> = {
	"x-content-type-options": "nosniff",
	"referrer-policy": "no-referrer",
	"x-frame-options": "DENY",
	"strict-transport-security": "max-age=31536000",
	"permissions-policy": "camera=(), microphone=(), payment=()",
	// SSO uses full navigation (`window.location`), not a popup, so a cross-origin
	// opener is not needed. COEP is not set: `require-corp` would
	// block images from object storage on another domain (`img-src https:`).
	"cross-origin-opener-policy": "same-origin",
	"cross-origin-resource-policy": "same-origin",
};

export function applySecurityHeaders(headers: Headers): void {
	for (const [name, value] of Object.entries(SECURITY_HEADERS)) {
		headers.set(name, value);
	}
}
