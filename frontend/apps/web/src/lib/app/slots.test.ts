// Tests cross-module extension slots: slot entries only show when their owning module
// is installed and the user is permitted, and empty slots never show.
import { describe, expect, test } from "bun:test";
import { MODULES } from "../shared/modules/index";
import { SCHEMA } from "../shared/schema/schema";
import {
	DETAIL_SLOT_NAMES,
	SLOTS,
	SUBJECT_SLOTS,
	slotsForTable,
	visibleSlots,
} from "./slots";

const MODULE_CODES = new Set(MODULES.map((module) => module.code));
const ALL = [...DETAIL_SLOT_NAMES];

describe("slot ekstensi", () => {
	test("setiap slot baku punya tabel induk dan entri", () => {
		const subjects = new Set(Object.values(SUBJECT_SLOTS).flat());
		const missing = ALL.filter(
			(name) => !subjects.has(name) || !SLOTS[name]?.length,
		);
		expect(missing).toEqual([]);
	});

	test("entri slot menunjuk tabel dan modul yang nyata", () => {
		const broken = ALL.flatMap((name) =>
			SLOTS[name]
				.filter(
					(slot) =>
						!SCHEMA[slot.table] ||
						!MODULE_CODES.has(slot.requires_module) ||
						!slot.label ||
						!slot.fk,
				)
				.map((slot) => `${name} → ${slot.table}/${slot.requires_module}`),
		);
		expect(broken).toEqual([]);
	});

	test("kolom entri slot ada di tabelnya", () => {
		const unknown = ALL.flatMap((name) =>
			SLOTS[name].flatMap((slot) => {
				const names = new Set(
					(SCHEMA[slot.table]?.columns ?? []).map((column) => column.name),
				);
				return (slot.columns ?? [])
					.filter((column) => !names.has(column))
					.map((column) => `${slot.table}.${column}`);
			}),
		);
		expect(unknown).toEqual([]);
	});

	test("tab detail siswa memuat BK hanya saat modul counseling aktif", () => {
		const withCounseling = slotsForTable("mod_students", {
			enabledModules: ["students", "counseling"],
			permissions: ["COUNSELING_READ"],
		}).map((slot) => slot.label);
		const withoutCounseling = slotsForTable("mod_students", {
			enabledModules: ["students"],
			permissions: ["COUNSELING_READ"],
		});
		expect(withCounseling).toContain("Bimbingan & konseling");
		expect(withoutCounseling).toEqual([]);
	});

	test("slot tanpa izin tidak tampil, tetapi optimistis saat izin belum dimuat", () => {
		const ctx = { enabledModules: ["students", "counseling"] };
		expect(
			visibleSlots("student.detail.tabs", { ...ctx, permissions: [] }),
		).toHaveLength(1);
		expect(
			visibleSlots("student.detail.tabs", {
				...ctx,
				permissions: ["ACADEMIC_READ"],
			}),
		).toEqual([]);
	});

	test("slot tidak dikenal tidak menghasilkan tab", () => {
		expect(
			visibleSlots("dashboard.widgets", {
				enabledModules: ["students"],
				permissions: [],
			}),
		).toEqual([]);
		expect(
			slotsForTable("mod_invoices", {
				enabledModules: ["invoicing"],
				permissions: [],
			}),
		).toEqual([]);
	});
});
