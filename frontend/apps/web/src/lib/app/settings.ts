// Kunci & bentuk setelan `/api/v1/settings` (K-51): hanya kunci yang punya pembaca.
// Daftar ini harus sama dengan `settings::SETTING_KEYS` di backend; uji
// `settingsContract.test.ts` menjaga agar keduanya tidak menyimpang.
export const SETTING_SPECS = [
	{
		key: "notification_digest",
		label: "Ringkasan notifikasi harian",
		kind: "BOOLEAN",
		reader: "notifications::digest_enabled",
		hint: "Bila aktif, email notifikasi peristiwa ditahan dan dikirim sebagai ringkasan harian. Notifikasi di aplikasi tetap muncul.",
	},
	{
		key: "session_timeout_minutes",
		label: "Batas diam sesi admin (menit)",
		kind: "INTEGER",
		min: 5,
		max: 480,
		reader: "settings::session_timeout_minutes",
		hint: "Nilai 5–480 menit. Ini batas yang diinginkan ruang kerja, bukan pengganti masa berlaku token akses.",
	},
	{
		key: "maintenance_banner",
		label: "Spanduk pemeliharaan",
		kind: "TEXT",
		max_len: 500,
		reader: "GET /api/v1/system/status",
		hint: "Tampil di semua halaman bila diisi. Kosongkan untuk menyembunyikan spanduk.",
	},
] as const;

export type SettingKey = (typeof SETTING_SPECS)[number]["key"];
export type SettingKind = (typeof SETTING_SPECS)[number]["kind"];

export interface SettingDefaults {
	notification_digest: boolean;
	session_timeout_minutes: number | null;
	maintenance_banner: string;
}

export const SETTING_DEFAULTS: SettingDefaults = {
	notification_digest: false,
	session_timeout_minutes: null,
	maintenance_banner: "",
};

const SPEC_BY_KEY = new Map<string, (typeof SETTING_SPECS)[number]>(
	SETTING_SPECS.map((spec) => [spec.key, spec]),
);

/** Kunci tidak dikenal (mis. `identitas`, `penomoran` yang sudah dihapus) → `null`. */
export function settingSpec(
	key: string,
): (typeof SETTING_SPECS)[number] | null {
	return SPEC_BY_KEY.get(key) ?? null;
}

/**
 * Validasi nilai sesuai jenis kunci; pesan galat sama dengan backend
 * (`SETTING_INVALID_VALUE`).
 */
export function settingValueProblem(
	key: string,
	value: unknown,
): string | null {
	const spec = SPEC_BY_KEY.get(key);
	if (!spec) return "Kunci setelan tidak dikenali atau sudah dihapus.";
	if (spec.kind === "BOOLEAN") {
		return typeof value === "boolean"
			? null
			: `Nilai \`${key}\` harus true atau false.`;
	}
	if (spec.kind === "INTEGER") {
		if (typeof value !== "number" || !Number.isInteger(value)) {
			return `Nilai \`${key}\` harus bilangan bulat.`;
		}
		if (value < spec.min || value > spec.max) {
			return `Nilai \`${key}\` harus antara ${spec.min} dan ${spec.max}.`;
		}
		return null;
	}
	if (typeof value !== "string") return `Nilai \`${key}\` harus teks.`;
	return Array.from(value).length > spec.max_len
		? `Nilai \`${key}\` maksimal ${spec.max_len} karakter.`
		: null;
}

/** Ubah nilai tersimpan (JSON) menjadi state formulir; nilai tak sesuai → bawaan. */
export function settingDefaults(
	rows: Array<{ setting_key: string; value: unknown }>,
): SettingDefaults {
	const out: SettingDefaults = { ...SETTING_DEFAULTS };
	for (const row of rows) {
		const spec = SPEC_BY_KEY.get(row.setting_key);
		if (!spec || settingValueProblem(row.setting_key, row.value) !== null)
			continue;
		if (spec.key === "notification_digest")
			out.notification_digest = row.value as boolean;
		else if (spec.key === "session_timeout_minutes") {
			// Baris kosong (null) berarti pakai bawaan; disimpan sebagai teks kosong di form.
			out.session_timeout_minutes = row.value as number | null;
		} else if (spec.key === "maintenance_banner")
			out.maintenance_banner = row.value as string;
	}
	return out;
}

/** Nilai yang dikirim: hanya kunci yang berubah; teks kosong dihapus (null) agar bawaan berlaku. */
export function changedSettings(
	original: SettingDefaults,
	current: SettingDefaults,
): Array<{ key: SettingKey; value: unknown }> {
	const out: Array<{ key: SettingKey; value: unknown }> = [];
	if (current.notification_digest !== original.notification_digest) {
		out.push({
			key: "notification_digest",
			value: current.notification_digest,
		});
	}
	if (current.session_timeout_minutes !== original.session_timeout_minutes) {
		out.push({
			key: "session_timeout_minutes",
			value: current.session_timeout_minutes ?? null,
		});
	}
	if (
		current.maintenance_banner.trim() !== original.maintenance_banner.trim()
	) {
		out.push({
			key: "maintenance_banner",
			value: current.maintenance_banner.trim(),
		});
	}
	return out;
}

/** Validasi state formulir sebelum dikirim; mengembalikan pesan pertama yang bermasalah. */
export function formProblem(current: SettingDefaults): string | null {
	if (current.session_timeout_minutes !== null) {
		const problem = settingValueProblem(
			"session_timeout_minutes",
			current.session_timeout_minutes,
		);
		if (problem) return problem;
	}
	return settingValueProblem(
		"maintenance_banner",
		current.maintenance_banner.trim(),
	);
}

/** Peran bawaan yang relevan untuk kebijakan MFA di UI (urutan tampil). */
export const MFA_POLICY_HINT =
	"Peran yang dicentang wajib mendaftarkan aplikasi autentikator saat masuk pertama kali. Perubahan berlaku untuk semua pengguna ruang kerja ini.";
