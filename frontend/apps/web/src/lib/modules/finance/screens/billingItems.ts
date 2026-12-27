// Types and wording of billing items (`/api/v1/invoicing/billing-items`).
import { addDays, dateLongId, isoDate } from "../../../shared/core/format";

export interface ClassRef {
	institution_id: string;
	name: string;
}

export interface Audience {
	everyone: boolean;
	institution_ids: string[];
	classes: ClassRef[];
	grade_level_ids: string[];
	entry_years: number[];
	genders: string[];
	student_ids: string[];
	excluded_student_ids: string[];
}

export type ScheduleKind =
	"MANUAL" | "DAILY" | "WEEKLY" | "MONTHLY" | "SEMESTER" | "YEARLY" | "DATES";

export interface Schedule {
	kind: ScheduleKind;
	starts_on: string | null;
	ends_on: string | null;
	weekdays: number[];
	run_dates: string[];
}

export interface BillingItem {
	id: string;
	name: string;
	amount_minor: number;
	audience: Audience;
	schedule: Schedule;
	due_days: number;
	status: "ACTIVE" | "PAUSED" | "ENDED";
	next_run_on: string | null;
	last_run_on: string | null;
	invoice_count: number;
	billed_minor: number;
	paid_minor: number;
}

export interface BillingRun {
	id: string;
	title: string;
	invoice_count: number;
	total_minor: number;
	automatic: boolean;
	last_error: string | null;
	updated_at: string;
}

export interface StudentName {
	student_id: string;
	full_name: string;
}

export interface BillingItemDetail extends BillingItem {
	runs: BillingRun[];
	students: StudentName[];
}

export interface Recipient extends StudentName {
	nis: string | null;
	class_name: string | null;
	institution_id: string;
	institution_name: string;
}

export interface Preview {
	count: number;
	institutions: { id: string; name: string; count: number }[];
	recipients: Recipient[];
	skipped_institutions: string[];
}

export interface AudienceOptions {
	institutions: { id: string; name: string; billable: boolean }[];
	classes: ClassRef[];
	grade_levels: { id: string; name: string; institution_id: string | null }[];
	entry_years: number[];
}

export interface Issued {
	title: string;
	created: number;
	already_billed: number;
	total_minor: number;
	skipped_institutions: string[];
}

export const WEEKDAYS = [
	"Senin",
	"Selasa",
	"Rabu",
	"Kamis",
	"Jumat",
	"Sabtu",
	"Minggu",
] as const;

export const SCHEDULE_OPTIONS: { value: ScheduleKind; label: string }[] = [
	{ value: "MANUAL", label: "Sekali, saya terbitkan sendiri" },
	{ value: "DAILY", label: "Otomatis tiap hari" },
	{ value: "WEEKLY", label: "Otomatis tiap minggu" },
	{ value: "MONTHLY", label: "Otomatis tiap bulan" },
	{ value: "SEMESTER", label: "Otomatis tiap semester (6 bulan)" },
	{ value: "YEARLY", label: "Otomatis tiap tahun" },
	{ value: "DATES", label: "Otomatis pada tanggal tertentu" },
];

export function emptyAudience(): Audience {
	return {
		everyone: false,
		institution_ids: [],
		classes: [],
		grade_level_ids: [],
		entry_years: [],
		genders: [],
		student_ids: [],
		excluded_student_ids: [],
	};
}

export function hasCriteria(a: Audience): boolean {
	return (
		a.institution_ids.length +
			a.classes.length +
			a.grade_level_ids.length +
			a.entry_years.length +
			a.genders.length >
		0
	);
}

function weekday(date: string): string {
	// `getDay` starts at Sunday; the labels start at Monday.
	return WEEKDAYS[(new Date(`${date}T00:00:00`).getDay() + 6) % 7];
}

export function describeSchedule(s: Schedule): string {
	const start = s.starts_on;
	const until = s.ends_on ? `, sampai ${dateLongId(s.ends_on)}` : "";
	const day = start ? Number(start.slice(8, 10)) : 0;
	switch (s.kind) {
		case "MANUAL":
			return "Sekali, diterbitkan sendiri";
		case "DAILY":
			return s.weekdays.length > 0
				? `Tiap ${s.weekdays.map((d) => WEEKDAYS[d - 1]).join(", ")}${until}`
				: `Tiap hari${until}`;
		case "WEEKLY":
			return start ? `Tiap ${weekday(start)}${until}` : "Tiap minggu";
		case "MONTHLY":
			return `Tiap bulan, tanggal ${day}${until}`;
		case "SEMESTER":
			return start
				? `Tiap 6 bulan sejak ${dateLongId(start)}${until}`
				: "Tiap semester";
		case "YEARLY":
			return start
				? `Tiap tahun sejak ${dateLongId(start)}${until}`
				: "Tiap tahun";
		case "DATES":
			return `Pada ${s.run_dates.map((d) => dateLongId(d)).join(", ")}`;
	}
}

/** One line per item in the list, e.g. "Kelas 7A · masuk 2026 · perempuan". */
export function describeAudience(
	a: Audience,
	options: AudienceOptions | null,
): string {
	const parts: string[] = [];
	if (a.institution_ids.length > 0) {
		parts.push(
			a.institution_ids
				.map((id) => options?.institutions.find((i) => i.id === id)?.name)
				.filter(Boolean)
				.join(", ") || `${a.institution_ids.length} lembaga`,
		);
	}
	const classes = [
		...a.grade_level_ids.map(
			(id) => options?.grade_levels.find((g) => g.id === id)?.name ?? "tingkat",
		),
		...a.classes.map((c) => c.name),
	];
	if (classes.length > 0) {
		parts.push(`Kelas ${[...new Set(classes)].join(", ")}`);
	}
	if (a.entry_years.length > 0) {
		parts.push(`masuk ${a.entry_years.join(", ")}`);
	}
	if (a.genders.length === 1) {
		parts.push(a.genders[0] === "L" ? "laki-laki" : "perempuan");
	}
	const byCriteria = a.everyone || hasCriteria(a);
	let text = parts.join(" · ") || (byCriteria ? "Semua siswa aktif" : "");
	if (a.student_ids.length > 0) {
		text = text
			? `${text}, ditambah ${a.student_ids.length} siswa`
			: `${a.student_ids.length} siswa pilihan`;
	}
	if (a.excluded_student_ids.length > 0) {
		text += `, kecuali ${a.excluded_student_ids.length} siswa`;
	}
	return text;
}

/** What still has to be filled in, or null when the item can be saved. */
export function itemProblem(
	name: string,
	amountMinor: number | null,
	audience: Audience,
	schedule: Schedule,
): string | null {
	if (!name.trim()) return "Isi nama item tagihan.";
	if (!amountMinor) return "Isi nominal tagihan.";
	if (
		!audience.everyone &&
		!hasCriteria(audience) &&
		audience.student_ids.length === 0
	) {
		return "Pilih siapa yang ditagih.";
	}
	if (schedule.kind === "DATES" && schedule.run_dates.length === 0) {
		return "Tambahkan minimal satu tanggal terbit.";
	}
	if (
		schedule.kind !== "MANUAL" &&
		schedule.kind !== "DATES" &&
		!schedule.starts_on
	) {
		return "Isi tanggal terbit pertama.";
	}
	if (
		schedule.starts_on &&
		schedule.ends_on &&
		schedule.ends_on < schedule.starts_on
	) {
		return "Tanggal berakhir tidak boleh sebelum tanggal terbit pertama.";
	}
	return null;
}

export function tomorrow(now = new Date()): string {
	return isoDate(addDays(now, 1));
}
