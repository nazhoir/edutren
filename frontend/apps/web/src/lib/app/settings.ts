// Keys & shapes of `/api/v1/settings` settings (K-51): only keys that have a reader.
// This list must match `settings::SETTING_KEYS` in the backend; the
// `settingsContract.test.ts` test keeps the two from diverging.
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

/** Unknown keys (e.g. the removed `identitas`, `penomoran`) → `null`. */
export function settingSpec(
	key: string,
): (typeof SETTING_SPECS)[number] | null {
	return SPEC_BY_KEY.get(key) ?? null;
}

/**
 * Validate a value per key type; error messages match the backend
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

/** Turn a stored value (JSON) into form state; mismatched values → default. */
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
			// An empty row (null) means use the default; stored as empty text in the form.
			out.session_timeout_minutes = row.value as number | null;
		} else if (spec.key === "maintenance_banner")
			out.maintenance_banner = row.value as string;
	}
	return out;
}

/** Values sent: only changed keys; empty text is deleted (null) so the default applies. */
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

/** Validate form state before sending; returns the first problem message. */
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

/** Built-in roles relevant to the MFA policy in the UI (display order). */
export const MFA_POLICY_HINT =
	"Peran yang dicentang wajib mendaftarkan aplikasi autentikator saat masuk pertama kali. Perubahan berlaku untuk semua pengguna ruang kerja ini.";
