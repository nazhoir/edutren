// Initial setup flow rules (navigation audit Phase 5): wizard steps, license
// token format, and specific license error messages. Pure so it can be tested with
// `bun test` without rendering components.

export const SETUP_STEPS = [
	"Admin instans",
	"Ruang kerja",
	"Modul",
	"Domain",
	"Selesai",
] as const;

export type SetupStepState = "done" | "current" | "upcoming";

/** State of one step (1-based) relative to the active step. */
export function setupStepState(step: number, current: number): SetupStepState {
	if (step < current) return "done";
	if (step === current) return "current";
	return "upcoming";
}

/**
 * Check the license token's shape before sending.
 *
 * `signed` comes from `license_signed` (`/workspace-options`): when the server
 * verifies signatures, the token must look like `EDT1.<payload>.<sig>`.
 * Without a public key (legacy/dev mode) a length of at least 8 characters is enough.
 *
 * Tokens from the Edutren dashboard (api.edutren.com) are PASETO
 * `v4.public.<body>[.<footer>]` and are accepted too.
 */
/** Awalan token lisensi dari dashboard Edutren (PASETO v4.public). */
export const CONSOLE_TOKEN_PREFIX = "v4.public.";

export function licenseTokenProblem(
	raw: string,
	signed: boolean,
): string | null {
	const token = raw.trim();
	if (!token) return "Token dari Edutren wajib diisi.";
	if (!signed) {
		return token.length >= 8 ? null : "Token dari Edutren wajib diisi.";
	}
	if (token.startsWith(CONSOLE_TOKEN_PREFIX)) {
		const parts = token.slice(CONSOLE_TOKEN_PREFIX.length).split(".");
		if (
			parts.length < 1 ||
			parts.length > 2 ||
			parts.some((part) => !/^[A-Za-z0-9_-]+$/.test(part))
		) {
			return "Token lisensi tidak lengkap. Salin ulang seluruh token dari dashboard Edutren.";
		}
		return null;
	}
	if (!token.startsWith("EDT1.")) {
		return "Token lisensi harus diawali v4.public. (salin dari dashboard Edutren) atau EDT1. (token dari Edutren Console).";
	}
	const parts = token.split(".");
	if (parts.length !== 3 || parts.some((part) => !part) || /\s/.test(token)) {
		return "Token lisensi harus terdiri dari tiga bagian: EDT1.<payload>.<tanda tangan>.";
	}
	return null;
}

const LICENSE_ERROR_TEXT: Record<string, string> = {
	LICENSE_IP_MISMATCH:
		"Token lisensi sudah diaktifkan di server lain. Satu token hanya boleh dipakai pada satu IP server. Hubungi Edutren bila server dipindahkan.",
	LICENSE_REVOKED:
		"Token lisensi sudah dicabut. Minta token baru di Edutren Console lalu coba lagi.",
	LICENSE_EXPIRED:
		"Token lisensi sudah kedaluwarsa. Minta token baru di Edutren Console lalu coba lagi.",
	LICENSE_SIGNATURE_INVALID:
		"Tanda tangan token lisensi tidak sah. Salin ulang token dari Edutren Console.",
	LICENSE_TOKEN_MALFORMED:
		"Token lisensi tidak dikenali. Salin ulang token dari Edutren Console.",
	LICENSE_VERSION_UNSUPPORTED:
		"Versi token lisensi tidak didukung. Perbarui atau minta token baru di Edutren Console.",
	LICENSE_ISSUER_MISMATCH:
		"Token lisensi diterbitkan pihak lain. Gunakan token dari Edutren Console resmi.",
	LICENSE_KEY_NOT_CONFIGURED:
		"Server belum dikonfigurasi untuk memverifikasi lisensi (EDUTREN_LICENSE_PUBLIC_KEY kosong). Hubungi pengelola server.",
	LICENSE_ACTIVATION_UNAVAILABLE:
		"Edutren Console tidak dapat dihubungi untuk mengaktifkan token lisensi. Coba lagi beberapa saat.",
	LICENSE_ACTIVATION_REJECTED:
		"Aktivasi token lisensi ditolak Edutren Console. Coba lagi beberapa saat.",
	LICENSE_ACTIVATION_BAD_RESPONSE:
		"Respons aktivasi lisensi dari Edutren Console tidak dapat dibaca. Coba lagi beberapa saat.",
	// Kode dari dashboard Edutren (api.edutren.com, token v4.public).
	LICENSE_NOT_REGISTERED:
		"Token lisensi tidak dikenal oleh Edutren. Salin ulang token dari dashboard Edutren.",
	LICENSE_NOT_YET_VALID:
		"Token lisensi belum berlaku. Coba lagi nanti atau periksa jam server.",
	LICENSE_BOUND_ELSEWHERE:
		"Token lisensi sudah dipakai di instalasi lain. Hubungi Edutren bila server dipindahkan.",
	LICENSE_IP_LIMIT:
		"IP server ini sudah memakai token aktif sebanyak batas yang diizinkan Edutren.",
	LICENSE_TOKEN_STALE:
		"Token lisensi sudah diperpanjang. Salin token terbaru dari dashboard Edutren.",
	LICENSE_INSTALLATION_ID_INVALID:
		"ID instalasi server ini tidak diterima Edutren. Hubungi pengelola server.",
	LICENSE_INSTALLATION_ID_MISSING:
		"Server belum punya ID instalasi untuk aktivasi lisensi. Hubungi pengelola server.",
	LICENSE_DEVELOPMENT_DOMAIN_NOT_ALLOWED:
		"Lisensi pengembangan hanya berlaku di localhost atau jaringan lokal.",
	LICENSE_ORG_TYPE_MISMATCH:
		"Jenis token tidak cocok: token yayasan untuk membuat Yayasan, token lembaga untuk lembaga mandiri.",
	LICENSE_LOCKED:
		"Aplikasi terkunci karena lisensi Edutren tidak aktif atau server belum melapor ke Edutren. Data tetap bisa dibaca; hubungi admin untuk memulihkan lisensi.",
	LICENSE_ADMIN_REQUIRED:
		"Hanya admin ruang kerja ini yang dapat mengganti token lisensi.",
	LICENSE_ORG_TYPE_INVALID:
		"Jenis organisasi pada token lisensi tidak dikenal. Salin ulang token dari dashboard Edutren.",
};

/** User-friendly license error messages; other codes use the server message. */
export function licenseErrorText(
	code: string | null | undefined,
	fallback: string,
): string {
	if (!code) return fallback;
	return LICENSE_ERROR_TEXT[code] ?? fallback;
}
