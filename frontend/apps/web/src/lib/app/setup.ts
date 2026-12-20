// Aturan alur penyiapan awal (Fase 5 audit navigasi): langkah wizard, format
// token lisensi, dan pesan galat lisensi yang spesifik. Murni agar dapat diuji
// `bun test` tanpa merender komponen.

export const SETUP_STEPS = [
	"Admin instans",
	"Ruang kerja",
	"Modul",
	"Domain",
	"Selesai",
] as const;

export type SetupStepState = "done" | "current" | "upcoming";

/** Keadaan satu langkah (1-based) terhadap langkah aktif. */
export function setupStepState(step: number, current: number): SetupStepState {
	if (step < current) return "done";
	if (step === current) return "current";
	return "upcoming";
}

/**
 * Periksa bentuk token lisensi sebelum dikirim.
 *
 * `signed` berasal dari `license_signed` (`/workspace-options`): bila server
 * memverifikasi tanda tangan, token wajib berbentuk `EDT1.<payload>.<sig>`.
 * Tanpa kunci publik (mode lama/dev) cukup panjang minimal 8 karakter.
 */
export function licenseTokenProblem(
	raw: string,
	signed: boolean,
): string | null {
	const token = raw.trim();
	if (!token) return "Token dari Edutren wajib diisi.";
	if (!signed) {
		return token.length >= 8 ? null : "Token dari Edutren wajib diisi.";
	}
	if (!token.startsWith("EDT1.")) {
		return "Token lisensi harus diawali EDT1. (token dari Edutren Console).";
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
};

/** Pesan galat lisensi yang ramah pengguna; kode lain memakai pesan server. */
export function licenseErrorText(
	code: string | null | undefined,
	fallback: string,
): string {
	if (!code) return fallback;
	return LICENSE_ERROR_TEXT[code] ?? fallback;
}
