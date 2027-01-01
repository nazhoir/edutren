import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { MODULES } from "../../modules/index";
import { COLUMN_LABELS, ENUM_LABELS } from "../../shared/core/labels";
import { SCHEMA } from "../../shared/schema/schema";
import { writeEndpointForTable } from "../adapter";
import { FIELD_GUIDES } from "./fieldGuides";
import {
	acceptedFields,
	formProblems,
	formSections,
	liveColumns,
	listColumns,
	typedField,
	valueProblem,
} from "./form";

/** Screens drawn from the schema; the ones with a component of their own ask in their own words. */
const VIEWS = MODULES.flatMap((module) =>
	module.views
		.filter((view) => !view.custom)
		.map((view) => ({
			name: `${module.code}/${view.key}`,
			view,
			columns: liveColumns(SCHEMA[view.table]?.columns),
		})),
);

const asked = VIEWS.flatMap(({ name, view, columns }) => {
	const endpoint = writeEndpointForTable(view.table, view.module);
	if (view.readonly || view.create === false || !endpoint) return [];
	const fields = formSections(view, columns).flatMap(({ fields }) => fields);
	return [
		{ name, view, fields: acceptedFields(endpoint, view.table, fields, false) },
	];
});

describe("setiap isian jelas maksudnya", () => {
	test("dua isian dalam satu formulir tidak berlabel sama", () => {
		const twice = asked.flatMap(({ name, fields }) => {
			const labels = fields.map(({ label }) => label);
			return labels
				.filter((label, index) => labels.indexOf(label) !== index)
				.map((label) => `${name}: ${label}`);
		});
		expect(twice).toEqual([]);
	});

	test("setiap isian dan kolom daftar punya label Indonesia", () => {
		const raw = VIEWS.flatMap(({ name, view, columns }) => {
			const shown = [
				...listColumns(view, columns).map((column) => column.name),
				...(asked.find((form) => form.name === name)?.fields ?? []).map(
					(field) => field.name,
				),
			];
			return shown
				.filter((column) => {
					const label =
						view.fields?.[column]?.label ??
						FIELD_GUIDES[view.table]?.[column]?.label;
					return !label && !COLUMN_LABELS[column];
				})
				.map((column) => `${name}: ${column}`);
		});
		expect(raw).toEqual([]);
	});

	test("setiap pilihan punya label Indonesia", () => {
		const raw = VIEWS.flatMap(({ name, view, columns }) =>
			columns.flatMap((column) => {
				if (view.fields?.[column.name]?.options) return [];
				return (
					(column.enum ?? [])
						// Grades and phases are single letters.
						.filter((value) => value.length > 1 && !ENUM_LABELS[value])
						.map((value) => `${name}: ${column.name}=${value}`)
				);
			}),
		);
		expect(raw).toEqual([]);
	});

	test("petunjuk menunjuk kolom yang ada", () => {
		const unknown = Object.entries(FIELD_GUIDES).flatMap(([table, guides]) => {
			const columns = liveColumns(SCHEMA[table]?.columns).map(
				(column) => column.name,
			);
			return Object.keys(guides)
				.filter((column) => !columns.includes(column))
				.map((column) => `${table}.${column}`);
		});
		expect(unknown).toEqual([]);
	});

	test("daftar saran dikenal server", () => {
		const server = readFileSync(
			join(
				import.meta.dir,
				"../../../../../../../backend/crates/edutren-core/src/refs.rs",
			),
			"utf8",
		);
		const lists = Object.values(FIELD_GUIDES)
			.flatMap((guides) => Object.values(guides))
			.flatMap((guide) => guide.suggest?.list ?? []);
		expect(lists.length).toBeGreaterThan(0);
		expect(lists.filter((list) => !server.includes(`"${list}"`))).toEqual([]);
	});

	test("petunjuk tampilan menang atas petunjuk tabel", () => {
		const column = liveColumns(SCHEMA.trn_passengers?.columns).find(
			({ name }) => name === "stop_name",
		);
		if (!column) throw new Error("kolom stop_name hilang");
		const view = VIEWS.find(
			({ view }) => view.table === "trn_passengers",
		)?.view;
		if (!view) throw new Error("tampilan penumpang hilang");
		expect(typedField(view, column).placeholder).toContain("masjid");
		const own = { ...view, fields: { stop_name: { placeholder: "Halte" } } };
		expect(typedField(own, column).placeholder).toBe("Halte");
	});
});

describe("isian yang salah ditolak sebelum dikirim", () => {
	const field = (table: string, name: string) => {
		const view = VIEWS.find((entry) => entry.view.table === table)?.view;
		const column = liveColumns(SCHEMA[table]?.columns).find(
			(entry) => entry.name === name,
		);
		if (!view || !column) throw new Error(`${table}.${name} hilang`);
		return typedField(view, column);
	};

	test("format dan batas angka", () => {
		const nik = field("mod_applicants", "nik");
		expect(valueProblem(nik, "123")).toBe("NIK harus 16 digit angka.");
		expect(valueProblem(nik, "3201234567890123")).toBeNull();
		const year = field("alm_alumni", "graduation_year");
		expect(valueProblem(year, 24)).toContain("paling kecil");
		expect(valueProblem(year, 2024)).toBeNull();
		expect(valueProblem(year, 2024.5)).toContain("bilangan bulat");
		const email = field("alm_alumni", "email");
		expect(valueProblem(email, "budi")).toContain("e-mail lengkap");
	});

	test("nilai, persen, dan koordinat selalu punya batas", () => {
		const open = asked.flatMap(({ name, fields }) =>
			fields
				.filter(
					(entry) =>
						["number", "decimal"].includes(entry.kind) &&
						/(score|_pct|_percent|kktp|latitude|longitude|year|juz)$/.test(
							entry.name,
						) &&
						(entry.min === undefined || entry.max === undefined),
				)
				.map((entry) => `${name}: ${entry.name}`),
		);
		expect(open).toEqual([]);
	});

	test("nilai lama yang tidak diubah tidak menghalangi penyimpanan", () => {
		const nik = field("mod_applicants", "nik");
		const name = field("mod_applicants", "full_name");
		const values = { nik: "3201********0123", full_name: "Budi" };
		expect(formProblems([nik, name], values, { ...values })).toEqual({});
		expect(Object.keys(formProblems([nik, name], values))).toEqual(["nik"]);
		expect(
			Object.keys(formProblems([name], { full_name: " " }, { full_name: " " })),
		).toEqual(["full_name"]);
	});

	test("tanggal selesai tidak boleh mendahului tanggal mulai", () => {
		const fields = ["starts_on", "ends_on"].map((name) =>
			field("crs_batches", name),
		);
		const problems = (start: string, end: string) =>
			Object.keys(formProblems(fields, { starts_on: start, ends_on: end }));
		expect(problems("2026-07-10", "2026-07-09")).toEqual(["ends_on"]);
		expect(problems("2026-07-10", "2026-07-10")).toEqual([]);
	});
});
