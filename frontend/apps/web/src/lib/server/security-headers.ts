// Header keamanan untuk setiap respons web (F1.05). CSP diatur SvelteKit lewat
// `csp` di vite.config.ts (nonce per permintaan), bukan di sini. Nilai HSTS,
// Permissions-Policy, dan lainnya sama dengan gateway API
// (`bins/edutren-server/src/main.rs::apply_security_headers`). Browser
// mengabaikan HSTS yang diterima lewat HTTP, jadi aman dikirim di dev.
export const SECURITY_HEADERS: Readonly<Record<string, string>> = {
	"x-content-type-options": "nosniff",
	"referrer-policy": "no-referrer",
	"x-frame-options": "DENY",
	"strict-transport-security": "max-age=31536000",
	"permissions-policy": "camera=(), microphone=(), payment=()",
	// SSO memakai navigasi penuh (`window.location`), bukan popup, jadi opener
	// lintas origin tidak dibutuhkan. COEP tidak dipasang: `require-corp` akan
	// memblokir gambar dari object storage di domain lain (`img-src https:`).
	"cross-origin-opener-policy": "same-origin",
	"cross-origin-resource-policy": "same-origin",
};

export function applySecurityHeaders(headers: Headers): void {
	for (const [name, value] of Object.entries(SECURITY_HEADERS)) {
		headers.set(name, value);
	}
}
