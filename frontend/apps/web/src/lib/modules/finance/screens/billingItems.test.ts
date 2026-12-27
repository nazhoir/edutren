import { describe, expect, test } from "bun:test";
import {
	type AudienceOptions,
	describeAudience,
	describeSchedule,
	emptyAudience,
	itemProblem,
	type Schedule,
} from "./billingItems";

const schedule = (over: Partial<Schedule>): Schedule => ({
	kind: "MANUAL",
	starts_on: null,
	ends_on: null,
	weekdays: [],
	run_dates: [],
	...over,
});
const options: AudienceOptions = {
	institutions: [{ id: "i1", name: "SMP Uji", billable: true }],
	classes: [],
	grade_levels: [{ id: "g7", name: "VII", institution_id: null }],
	entry_years: [2026],
};

describe("item tagihan", () => {
	test("jadwal dijelaskan dengan kalimat biasa", () => {
		expect(
			describeSchedule(schedule({ kind: "DAILY", weekdays: [1, 5] })),
		).toBe("Tiap Senin, Jumat");
		expect(
			describeSchedule(schedule({ kind: "WEEKLY", starts_on: "2026-12-23" })),
		).toBe("Tiap Rabu");
		expect(
			describeSchedule(schedule({ kind: "MONTHLY", starts_on: "2027-01-10" })),
		).toBe("Tiap bulan, tanggal 10");
	});

	test("penerima gabungan", () => {
		const audience = {
			...emptyAudience(),
			institution_ids: ["i1"],
			grade_level_ids: ["g7"],
			classes: [{ institution_id: "i1", name: "8A" }],
			entry_years: [2026],
			genders: ["P"],
			student_ids: ["s1"],
			excluded_student_ids: ["s2", "s3"],
		};
		expect(describeAudience(audience, options)).toBe(
			"SMP Uji · Kelas VII, 8A · masuk 2026 · perempuan, ditambah 1 siswa, kecuali 2 siswa",
		);
		expect(
			describeAudience({ ...emptyAudience(), everyone: true }, options),
		).toBe("Semua siswa aktif");
	});

	test("isian yang kurang disebut satu per satu", () => {
		const all = { ...emptyAudience(), everyone: true };
		expect(itemProblem("", 1, all, schedule({}))).toContain("nama");
		expect(itemProblem("SPP", null, all, schedule({}))).toContain("nominal");
		expect(itemProblem("SPP", 1, emptyAudience(), schedule({}))).toContain(
			"siapa",
		);
		expect(itemProblem("SPP", 1, all, schedule({ kind: "MONTHLY" }))).toContain(
			"tanggal terbit pertama",
		);
		expect(itemProblem("SPP", 1, all, schedule({ kind: "DATES" }))).toContain(
			"tanggal",
		);
		expect(itemProblem("SPP", 1, all, schedule({}))).toBeNull();
	});
});
