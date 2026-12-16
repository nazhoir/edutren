// Helper jadwal fleksibel (siklus N-pekan / tanggal khusus) dan pembagian kelompok siswa per mapel.
import type { Row } from "./types";

function parseJsonArray<T>(raw: unknown, fallback: T[]): T[] {
	if (Array.isArray(raw)) return raw as T[];
	if (typeof raw === "string") {
		try {
			const parsed = JSON.parse(raw);
			if (Array.isArray(parsed)) return parsed as T[];
		} catch {
			return fallback;
		}
	}
	return fallback;
}

/** Nomor pekan ISO-day (1 = Senin .. 7 = Minggu) dari string tanggal YYYY-MM-DD. */
function isoDayOfWeek(dateStr: string): number {
	const [y, m, d] = dateStr.slice(0, 10).split("-").map(Number);
	const dt = new Date(Date.UTC(y, (m || 1) - 1, d || 1));
	const day = dt.getUTCDay();
	return day === 0 ? 7 : day;
}

function daysBetween(dateA: string, dateB: string): number {
	const [ya, ma, da] = dateA.slice(0, 10).split("-").map(Number);
	const [yb, mb, db] = dateB.slice(0, 10).split("-").map(Number);
	const msA = Date.UTC(ya, (ma || 1) - 1, da || 1);
	const msB = Date.UTC(yb, (mb || 1) - 1, db || 1);
	return Math.floor((msA - msB) / 86_400_000);
}

/** Selaras dengan fungsi PostgreSQL `edu_schedule_matches_date`. */
export function scheduleMatchesDate(
	schedule: Row,
	targetDate: string,
	periodStart?: string | null,
): boolean {
	const mode = String(schedule.schedule_mode ?? "EVERY_WEEK");
	if (mode === "CUSTOM_DATES") {
		const dates = parseJsonArray<string>(schedule.specific_dates, []).map((d) => String(d).slice(0, 10));
		return dates.includes(targetDate.slice(0, 10));
	}

	if (isoDayOfWeek(targetDate) !== Number(schedule.day_of_week)) {
		return false;
	}

	const cycleLength = Math.max(1, Number(schedule.cycle_length ?? 1));
	if (mode === "EVERY_WEEK" || cycleLength === 1) {
		return true;
	}

	const activeWeeks = parseJsonArray<number>(schedule.active_weeks, [1]).map(Number);
	const anchor = String(schedule.cycle_anchor_date ?? periodStart ?? "2026-07-13").slice(0, 10);
	const weekDiff = Math.floor(daysBetween(targetDate, anchor) / 7);
	const slotNum = (((weekDiff % cycleLength) + cycleLength) % cycleLength) + 1;
	return activeWeeks.includes(slotNum);
}

/** Label ringkas pola pekan untuk kartu jadwal & daftar jadwal. */
export function schedulePatternLabel(schedule: Row): string | null {
	if (schedule.week_label) return String(schedule.week_label);
	const mode = String(schedule.schedule_mode ?? "EVERY_WEEK");
	if (mode === "CUSTOM_DATES") {
		const dates = parseJsonArray<string>(schedule.specific_dates, []);
		return dates.length ? `${dates.length} tanggal khusus` : "Tanggal khusus";
	}
	const cycleLength = Math.max(1, Number(schedule.cycle_length ?? 1));
	if (mode === "CYCLE" && cycleLength > 1) {
		const weeks = parseJsonArray<number>(schedule.active_weeks, [1]);
		if (cycleLength === 2 && weeks.length === 1) {
			return weeks[0] === 1 ? "Pekan 1/2 (Ganjil)" : "Pekan 2/2 (Genap)";
		}
		return `Pekan ${weeks.join(", ")} / ${cycleLength}`;
	}
	return null;
}
