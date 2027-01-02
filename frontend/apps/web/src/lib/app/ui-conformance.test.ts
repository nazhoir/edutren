// Automatic UI conformance tests: rules that apply to every module
// are checked without a browser, so modules that fail cannot be published.
//
// What is checked:
//  1. Design tokens exist and text/background contrast meets WCAG AA (4.5:1) —.
//  2. Every module and view is complete (code, label, icon, real tables in the schema).
//  3. Every view declares a read permission; views that write declare a write permission.
//  4. No manual UUID inputs: UUID columns must use the entity picker.
//  5. Data views provide empty, loading, and failed states.
//  6. Every button has an accessible name (text or `aria-label`).
import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { ViewConfig } from "../modules/index";
import { MODULES } from "../modules/index";
import { SCHEMA } from "../shared/schema/schema";
import { ACTIONS, actionsFor } from "./actions";
import {
	isReadOnlyTable,
	readEndpointForTable,
	referenceEndpointForTable,
	staffReadEndpointForTable,
	writeEndpointForTable,
} from "./adapter";
import { ACTION_BODY, BODY_FIELDS, BODY_REQUIRED } from "./capabilities";
import {
	AUTO_COLUMNS,
	acceptedFields,
	canFill,
	coerceValue,
	formSections,
	kindOf,
	liveColumns,
	refusedByServer,
	toPayload,
	typedField,
	writableColumns,
} from "./data/form";

/** `import.meta.dir` = `src/lib/app`; all paths below are relative to `src`. */
const SRC = join(import.meta.dir, "..", "..");

function read(relative: string): string {
	return readFileSync(join(SRC, relative), "utf8");
}

function tokens(): Record<string, string> {
	const css = read("../../../packages/ui/src/tokens.css");
	const out: Record<string, string> = {};
	// The first declaration is the light value; theme blocks below only point to the
	// `--dark-*` tokens, which are checked on their own.
	for (const match of css.matchAll(/(--[a-z0-9-]+):\s*([^;]+);/g))
		if (!(match[1] in out)) out[match[1]] = match[2].trim();
	return out;
}

/** WCAG 2.2 contrast ratio for two `#rrggbb` colors. */
function contrast(foreground: string, background: string): number {
	const channel = (value: number) => {
		const ratio = value / 255;
		return ratio <= 0.03928 ? ratio / 12.92 : ((ratio + 0.055) / 1.055) ** 2.4;
	};
	const luminance = (hex: string) => {
		const digits = hex.replace("#", "");
		const [r, g, b] = [0, 2, 4].map((offset) =>
			channel(Number.parseInt(digits.slice(offset, offset + 2), 16)),
		);
		return 0.2126 * r + 0.7152 * g + 0.0722 * b;
	};
	const [a, b] = [luminance(foreground), luminance(background)].sort(
		(x, y) => y - x,
	);
	return (a + 0.05) / (b + 0.05);
}

const VIEWS: { code: string; view: ViewConfig }[] = MODULES.flatMap((module) =>
	module.views.map((view) => ({ code: module.code, view })),
);

/**
 * Standard components and their canonical files. Real screens already use the
 * `lib/shared/ui` kit; copying it to `@edutren/ui` would only duplicate code, so
 * what is guarded here is one name, one file (K-40).
 */
const KIT: Record<string, string> = {
	FilterBar: "lib/app/data/DynamicModuleView.svelte",
	EntityPicker: "lib/app/data/EntityPicker.svelte",
	FormField: "lib/app/data/TypedInput.svelte",
	StatusBadge: "lib/shared/ui/StatusBadge.svelte",
	FileUploader: "lib/shared/ui/form/FileInput.svelte",
	ConfirmDialog: "lib/shared/ui/Dialog.svelte",
	EmptyState: "../../../packages/ui/src/EmptyState.svelte",
	LoadingState: "../../../packages/ui/src/LoadingState.svelte",
	ErrorState: "../../../packages/ui/src/ErrorState.svelte",
};

describe("token desain", () => {
	test("himpunan token wajib ada", () => {
		const missing = [
			"--color-text",
			"--color-text-muted",
			"--color-bg",
			"--color-surface",
			"--color-accent",
			"--color-accent-soft",
			"--color-danger",
			"--color-border",
			"--font-sans",
			"--focus-ring-width",
			"--focus-ring-offset",
			"--size-touch-target",
		].filter((name) => !tokens()[name]);
		expect(missing).toEqual([]);
	});

	test("kontras teks memenuhi WCAG AA (4,5:1)", () => {
		const token = tokens();
		const pairs: [string, string][] = [
			["--color-text", "--color-bg"],
			["--color-text", "--color-surface"],
			["--color-text-muted", "--color-surface"],
			["--color-text-muted", "--color-bg"],
			["--color-accent", "--color-surface"],
			["--color-accent", "--color-accent-soft"],
			["--color-danger", "--color-surface"],
		];
		const failing = ["", "--dark-"].flatMap((theme) =>
			pairs
				.map(([text, background]) => {
					const fg = theme ? text.replace("--", theme) : text;
					const bg = theme ? background.replace("--", theme) : background;
					return {
						pair: `${fg} di ${bg}`,
						ratio: Number(contrast(token[fg], token[bg]).toFixed(2)),
					};
				})
				.filter((row) => !(row.ratio >= 4.5)),
		);
		expect(failing).toEqual([]);
	});

	test("tema gelap mengganti setiap token warna", () => {
		const token = tokens();
		const missing = Object.keys(token)
			.filter((name) => name.startsWith("--color-"))
			.filter((name) => !token[name.replace("--", "--dark-")]);
		expect(missing).toEqual([]);
	});

	test("fokus memenuhi kontras non-teks (3:1); garis tetap halus", () => {
		const token = tokens();
		for (const theme of ["--", "--dark-"]) {
			expect(
				contrast(token[`${theme}color-accent`], token[`${theme}color-surface`]),
			).toBeGreaterThanOrEqual(3);
			expect(
				contrast(token[`${theme}color-border`], token[`${theme}color-surface`]),
			).toBeLessThanOrEqual(3);
		}
		expect(
			Number.parseInt(token["--size-touch-target"], 10),
		).toBeGreaterThanOrEqual(44);
	});

	test("aplikasi memakai token, bukan warna fokus yang ditulis ulang", () => {
		const css = read("app.css");
		expect(css).toContain('@import "@edutren/ui/tokens.css"');
		expect(css).toContain(
			"outline: var(--focus-ring-width) solid var(--color-accent)",
		);
		expect(css.toLowerCase()).not.toContain("#0f766e");
	});
});

describe("kelengkapan modul", () => {
	test("setiap modul punya identitas dan minimal satu tampilan", () => {
		const incomplete = MODULES.filter(
			(module) =>
				!module.code ||
				!module.label ||
				!module.icon ||
				!module.description ||
				module.views.length === 0,
		).map((module) => module.code);
		expect(incomplete).toEqual([]);
	});

	test("kunci tampilan unik di dalam modul", () => {
		const duplicates = MODULES.filter(
			(module) =>
				new Set(module.views.map((view) => view.key)).size !==
				module.views.length,
		).map((module) => module.code);
		expect(duplicates).toEqual([]);
	});

	test("setiap tabel tampilan ada di skema", () => {
		const unknown = VIEWS.filter(
			({ view }) => !view.custom && !SCHEMA[view.table],
		).map(({ code, view }) => `${code}/${view.key} → ${view.table}`);
		expect(unknown).toEqual([]);
	});

	test("setiap tampilan punya label dan singular", () => {
		const missing = VIEWS.filter(
			({ view }) => !view.label || !view.singular,
		).map(({ code, view }) => `${code}/${view.key}`);
		expect(missing).toEqual([]);
	});
});

describe("kepatuhan izin", () => {
	test("setiap tampilan menyatakan izin baca", () => {
		expect(
			VIEWS.filter(({ view }) => !view.read).map(
				({ code, view }) => `${code}/${view.key}`,
			),
		).toEqual([]);
	});

	test("izin tulis hanya memakai kode izin yang dikenal", () => {
		const source = read("lib/shared/core/types.ts");
		const union = source.slice(
			source.indexOf("export type Permission"),
			source.indexOf(";", source.indexOf("export type Permission")),
		);
		const known = new Set(
			[...union.matchAll(/"([A-Z_]+)"/g)].map((match) => match[1]),
		);
		expect(known.size).toBeGreaterThan(10);
		const unknown = VIEWS.flatMap(({ code, view }) => {
			const declared = [view.read, view.write]
				.flat()
				.filter((value): value is string => Boolean(value));
			return declared
				.filter((value) => !known.has(value))
				.map((value) => `${code}/${view.key}: ${value}`);
		});
		expect(unknown).toEqual([]);
	});
});

describe("komponen baku", () => {
	test("setiap komponen baku ada pada satu berkas kanonik", () => {
		const missing = Object.entries(KIT)
			.filter(([, file]) => !existsSync(join(SRC, file)))
			.map(([name]) => name);
		expect(missing).toEqual([]);
	});
});

describe("input UUID manual", () => {
	test("halaman detail menyediakan tab riwayat audit", () => {
		const source = read("lib/app/data/RecordDetail.svelte");
		expect(source).toContain("audit-logs");
		expect(source).toContain("apiList<");
		expect(source).toContain("Riwayat");
	});

	test("setiap kolom UUID pada form memakai pemilih entitas", () => {
		const manual: string[] = [];
		for (const { code, view } of VIEWS) {
			if (view.readonly || view.custom) continue;
			const columns = SCHEMA[view.table]?.columns ?? [];
			for (const column of writableColumns(view, columns, null)) {
				if (column.kind !== "uuid") continue;
				if (AUTO_COLUMNS.has(column.name)) continue;
				if (kindOf(column) === "text")
					manual.push(`${code}/${view.key}.${column.name}`);
			}
		}
		expect(manual).toEqual([]);
	});

	/** Can the picker list this table? */
	const pickable = (table: string | undefined) =>
		Boolean(
			table &&
				(referenceEndpointForTable(table) ?? staffReadEndpointForTable(table)),
		);

	// Regression: a person field without a table fell back to a text box, and its value was
	// never sent (attendance, wallets).
	test("setiap pemilih entitas di form punya daftar pilihan", () => {
		const problems: string[] = [];
		for (const { code, view } of VIEWS) {
			if (view.readonly || view.custom || view.create === false) continue;
			const columns = liveColumns(SCHEMA[view.table]?.columns as never);
			for (const section of formSections(view, columns))
				for (const field of section.fields) {
					if (field.kind !== "entity" && field.kind !== "person") continue;
					const tables = field.refBy
						? Object.values(field.refBy.tables)
						: [field.ref];
					if (!tables.every(pickable))
						problems.push(`${code}/${view.key}.${field.name}`);
				}
		}
		expect(problems).toEqual([]);
	});

	test("tombol aksi memilih data dari daftar, bukan meminta id ketikan", () => {
		const problems: string[] = [];
		for (const table of Object.keys(SCHEMA))
			for (const action of actionsFor(table))
				for (const field of action.fields)
					if (
						/_id$/.test(field.name) &&
						!(
							(field.kind === "entity" || field.kind === "person") &&
							pickable(field.ref)
						)
					)
						problems.push(`${table}.${action.key}.${field.name}`);
		expect(problems).toEqual([]);
	});

	test("layar tidak meminta atau mencetak id mentah", () => {
		const problems: string[] = [];
		const walk = (dir: string) => {
			for (const entry of readdirSync(join(SRC, dir), {
				withFileTypes: true,
			})) {
				const path = `${dir}/${entry.name}`;
				if (entry.isDirectory()) walk(path);
				else if (
					/\.(svelte|ts)$/.test(entry.name) &&
					!entry.name.includes(".test.")
				) {
					const source = read(path);
					if (
						/(?:placeholder|label|hint)\s*[=:]\s*["'`][^"'`\n]*\bUUID\b/.test(
							source,
						)
					)
						problems.push(`${path}: meminta UUID`);
					const markup = source.replace(/<script[\s\S]*?<\/script>/g, "");
					if (/>[^<{]*\{(?![#:@]|fieldErrors)[^{}]*\.\w+_id\}/.test(markup))
						problems.push(`${path}: mencetak id`);
				}
			}
		};
		for (const dir of ["lib/app", "lib/modules", "lib/shared", "routes"])
			walk(dir);
		expect(problems).toEqual([]);
	});
});

// Regression: one refused column (often `status`) makes the server reject the whole form, so
// "Ubah" on 89 screens and "Tambah" on 8 screens could never save.
describe("form hanya mengirim kolom yang diterima server", () => {
	const editable = VIEWS.filter(
		({ view }) => !view.readonly && !isReadOnlyTable(view.table),
	);
	const fieldsOf = (view: ViewConfig) =>
		formSections(view, liveColumns(SCHEMA[view.table]?.columns as never))
			.filter((section) => !section.repeater)
			.flatMap((section) => section.fields);

	test.each(["post", "patch"] as const)(
		"jalur generik, metode %s",
		(method) => {
			const refused: string[] = [];
			let checked = 0;
			for (const { code, view } of editable) {
				const endpoint = writeEndpointForTable(view.table, code, method);
				if (!endpoint?.startsWith("/api/v1/rows/")) continue;
				checked++;
				const fields = acceptedFields(
					endpoint,
					view.table,
					fieldsOf(view),
					method === "patch",
				);
				const values = Object.fromEntries(fields.map((f) => [f.name, "1"]));
				for (const column of Object.keys(toPayload(fields, values)))
					if (refusedByServer(endpoint, view.table, column))
						refused.push(`${code}/${view.key}.${column}`);
			}
			expect(checked).toBeGreaterThan(5);
			expect(refused).toEqual([]);
		},
	);

	test("isian yang tampil selalu ikut dikirim", () => {
		const lost = editable.flatMap(({ code, view }) => {
			const fields = fieldsOf(view).filter((field) => !field.readonly);
			const sent = toPayload(
				fields,
				Object.fromEntries(fields.map((field) => [field.name, "1"])),
			);
			return fields
				.filter((field) => !(field.name in sent))
				.map((field) => `${code}/${view.key}.${field.name}`);
		});
		expect(lost).toEqual([]);
	});

	test("tombol Tambah hilang bila kolom wajibnya ditolak", () => {
		const blocked = editable
			.filter(
				({ code, view }) =>
					!canFill(
						writeEndpointForTable(view.table, code, "post"),
						view.table,
						fieldsOf(view),
					),
			)
			.map(({ code, view }) => `${code}/${view.key}`);
		expect(blocked).toEqual([]);
	});

	test("baris yang hanya dibuat aksi modul tidak punya tombol Tambah", () => {
		for (const [table, code] of [
			["edu_teaching_group_members", "academic"],
			["mod_asset_loans", "assets"],
		] as const) {
			expect(writeEndpointForTable(table, code, "post")).toBeNull();
			expect(writeEndpointForTable(table, code, "patch")).not.toBeNull();
		}
	});

	test("anggaran hibah terkunci setelah diputuskan, kolom lain tetap terbuka", () => {
		const view = VIEWS.find(({ view }) => view.table === "lppm_grants")?.view;
		const fields = fieldsOf(view as ViewConfig);
		const locked = (status: string) =>
			acceptedFields("/api/v1/rows/x", "lppm_grants", fields, true, status)
				.filter((field) => field.readonly && field.hint?.startsWith("Anggaran"))
				.map((field) => field.name);
		expect(locked("PROPOSED")).toEqual([]);
		expect(locked("APPROVED")).toEqual(["budget"]);
	});
});

// Regression: 30 lists had a column that was always empty and "Penyaluran" had none at all,
// because the configuration named planned columns that the database does not have.
describe("layar hanya menyebut kolom yang ada di basis data", () => {
	const live = (table: string) =>
		new Set([
			"id",
			...liveColumns(SCHEMA[table]?.columns as never).map((c) => c.name),
		]);

	test("kolom daftar, cari, saring, urut, dan formulir", () => {
		const unknown = VIEWS.flatMap(({ code, view }) => {
			const known = live(view.table);
			return [
				...(view.columns ?? []),
				...Object.values(view.columnsBy ?? {}).flat(),
				...(view.search ?? []),
				...(view.filters ?? []),
				...(view.sort ? [view.sort.field] : []),
				...(view.form ?? []).flatMap((section) => section.fields),
			]
				.filter((name) => !known.has(name))
				.map((name) => `${code}/${view.key}.${name}`);
		});
		expect(unknown).toEqual([]);
	});

	test("tab anak dan baris isian di dalam formulir", () => {
		const unknown = VIEWS.flatMap(({ code, view }) => [
			...(view.children || []).flatMap((child) => {
				const known = live(child.table);
				return [child.fk, ...(child.columns ?? [])]
					.filter((name) => !known.has(name))
					.map((name) => `${code}/${view.key} > ${child.table}.${name}`);
			}),
			...(view.form ?? []).flatMap(({ repeater }) => {
				if (!repeater) return [];
				const known = live(repeater.table);
				return repeater.fields
					.filter((name) => !known.has(name))
					.map((name) => `${code}/${view.key} > ${repeater.table}.${name}`);
			}),
		]);
		expect(unknown).toEqual([]);
	});
});

// Regression: a module endpoint drops a field it does not read without an error, so what the
// user typed was lost on 71 forms; other forms never asked for what the endpoint requires.
describe("form jalur modul cocok dengan isian yang dibaca endpoint", () => {
	const FORM_FEE = [
		"form_fee_minor",
		"fee_status",
		"fee_channel",
		"fee_paid_on",
		"fee_account_label",
		"fee_sender_name",
		"fee_reason",
	];
	/** Filled by the server or a later step, so the add form leaves them out. */
	const LEFT_OUT = new Set([
		// The code numbers a new objective; its place in the list is changed afterwards.
		"academic/tujuan-pembelajaran.sequence",
		// The database fills in the semester (K-105).
		"boarding/halaqah.period_id",
		"counseling/program.period_id",
		"elearning/kelas.period_id",
		"student_affairs/organisasi.period_id",
		"tahfidz/halaqah.period_id",
		"teaching_modules/modul.period_id",
		"boarding/penempatan.ends_on",
		"cbt/ujian.token",
		"courses/penilaian.result",
		"discipline/poin.referred_at",
		"employees/pegawai.member_number",
		"lppm_activities/kegiatan.journal_id",
		// Turned on by the server once the stock is received or counted.
		"pos/produk.track_stock",
		"pos/shift.cashier_user_id",
		"pos/shift.closed_at",
		"pos/shift.closing_cash_minor",
		"pos/shift.deposited_minor",
		"pos/shift.difference_minor",
		"pos/shift.expected_cash_minor",
		"pos/shift.note",
		"pos/shift.opened_at",
		"pos/shift.sales_total_minor",
		"pos/shift.voided_cash_minor",
		"pos/shift.voided_total_minor",
		"time_off/saldo.used_days",
		"academic/yudisium.thesis_id",
		// Set where the fee of the form is settled.
		...["students", "admissions"].flatMap((code) =>
			FORM_FEE.map((column) => `${code}/ppdb-pendaftar.${column}`),
		),
		"journal/naskah.submitted_at",
		"thesis/yudisium.thesis_id",
	]);
	const forms = VIEWS.filter(
		({ view }) =>
			!view.readonly &&
			!view.custom &&
			view.create !== false &&
			!isReadOnlyTable(view.table),
	).flatMap(({ code, view }) => {
		const endpoint = writeEndpointForTable(view.table, code, "post");
		if (!endpoint || endpoint.startsWith("/api/v1/rows/")) return [];
		const names = formSections(
			view,
			liveColumns(SCHEMA[view.table]?.columns as never),
		).flatMap((section) =>
			section.repeater
				? [section.repeater.field]
				: section.fields.map((field) => field.name),
		);
		return [
			{ name: `${code}/${view.key}`, table: view.table, endpoint, names },
		];
	});

	test("setiap endpoint dikenal", () => {
		expect(forms.length).toBeGreaterThan(60);
		expect(
			forms
				.filter(({ endpoint }) => !BODY_FIELDS[`post ${endpoint}`])
				.map(({ name }) => name),
		).toEqual([]);
	});

	test("isian yang tidak dibaca hanya status dan yang diisi server", () => {
		const lost = forms.flatMap(({ name, table, endpoint, names }) =>
			names
				.filter(
					(column) =>
						column !== "status" &&
						column !== "stage" &&
						refusedByServer(endpoint, table, column),
				)
				.map((column) => `${name}.${column}`),
		);
		expect(lost.filter((entry) => !LEFT_OUT.has(entry))).toEqual([]);
	});

	test("isian yang diwajibkan endpoint selalu ditanyakan", () => {
		// New rows of these are made on a page of their own.
		const elsewhere = new Set(
			VIEWS.filter(({ view }) => view.createPath).map(
				({ code, view }) => `${code}/${view.key}`,
			),
		);
		const missing = forms.filter(({ name }) => !elsewhere.has(name)).flatMap(({ name, endpoint, names }) =>
			(BODY_REQUIRED[`post ${endpoint}`] ?? [])
				.filter((column) => !names.includes(column))
				.map((column) => `${name}.${column}`),
		);
		expect(missing).toEqual([]);
	});
});

// Regression: moving a thesis to its next stage sent `stage` while the server reads `status`, so
// no student could graduate; five other actions dropped the reason or note that was typed.
test("isian aksi baris cocok dengan yang dibaca endpoint", () => {
	const wrong = new Set<string>();
	let checked = 0;
	for (const { code, view } of VIEWS) {
		const admin = { role_code: "INSTITUTION_ADMIN", is_superadmin: true };
		for (const action of actionsFor(view.table, code, admin as never)) {
			// `toBody` and an own dialog build the request themselves.
			if (action.toBody || action.dialog) continue;
			const { method, path } = action.request ?? {
				method: "post",
				path: `${readEndpointForTable(view.table, code)}/{id}/${action.key}`,
			};
			const body = ACTION_BODY[`${method} ${path}`];
			if (!body) continue;
			checked++;
			const sent = action.fields.map((field) => field.name);
			for (const name of sent)
				if (!body.reads.includes(name)) wrong.add(`${path}: ${name} dibuang`);
			for (const name of body.needs)
				if (!sent.includes(name)) wrong.add(`${path}: ${name} wajib`);
		}
	}
	expect(checked).toBeGreaterThan(60);
	expect([...wrong]).toEqual([]);
});

describe("formulir data orang (regresi jenis kelamin)", () => {
	// Regression: `mod_employees.gender` is `CHAR(1)` without a CHECK in the migration, so
	// `schema.generated.ts` reads it as `text`; `gender: { kind: "radio" }` without
	// options renders an empty radio fieldset (the gender input cannot be filled).
	const TARGETS: [module: string, view: string, table: string][] = [
		["employees", "pegawai", "mod_employees"],
		["students", "siswa", "mod_students"],
	];

	test.each(TARGETS)(
		"form %s/%s memuat pilihan jenis kelamin L/P yang bisa disimpan",
		(moduleCode, viewKey, table) => {
			const view = MODULES.find((m) => m.code === moduleCode)?.views.find(
				(v) => v.key === viewKey,
			);
			expect(view).toBeDefined();
			if (!view) return;
			const columns = liveColumns(SCHEMA[table]?.columns as never);
			const sections = formSections(view, columns, null);
			const field = sections
				.flatMap((section) => section.fields)
				.find((candidate) => candidate.name === "gender");
			expect(field).toBeDefined();
			if (!field) return;
			expect(field.kind).toBe("radio");
			expect(field.options.map((option) => option.value)).toEqual(["L", "P"]);
			expect(field.options.map((option) => option.label)).toEqual([
				"Laki-laki",
				"Perempuan",
			]);
			// Choice values must be included in the POST/PATCH payload.
			const payload = toPayload([field], { gender: "P" });
			expect(payload).toEqual({ gender: "P" });
		},
	);

	test("setiap field radio/select di form punya pilihan (tidak ada fieldset kosong)", () => {
		const empty: string[] = [];
		for (const module of MODULES) {
			for (const view of module.views) {
				const columns = liveColumns(SCHEMA[view.table]?.columns as never);
				for (const section of formSections(view, columns, null)) {
					for (const field of section.fields) {
						if (
							(field.kind === "radio" || field.kind === "select") &&
							field.options.length === 0
						) {
							empty.push(
								`${module.code}/${view.key} (${view.table}) → ${field.name}`,
							);
						}
					}
				}
			}
		}
		expect(empty).toEqual([]);
	});

	test("kolom gender tetap tersedia di detail dan daftar pegawai", () => {
		const view = MODULES.find((m) => m.code === "employees")?.views.find(
			(v) => v.key === "pegawai",
		);
		expect(view).toBeDefined();
		const column = SCHEMA.mod_employees.columns.find(
			(c) => c.name === "gender",
		);
		expect(column).toBeDefined();
		if (!view || !column) return;
		expect(typedField(view, column).options.length).toBe(2);
	});
});

describe("formulir ubah tidak merusak kolom di luar daftar", () => {
	// Regression: employee list rows do not hold NIP/contact, so a `null` value
	// was sent back as the text "null" (member_number) or cleared the column.
	test('nilai null tidak menjadi teks "null" saat dikirim balik', () => {
		const view = MODULES.find((m) => m.code === "employees")?.views.find(
			(v) => v.key === "pegawai",
		);
		expect(view).toBeDefined();
		if (!view) return;
		const columns = liveColumns(SCHEMA.mod_employees?.columns as never);
		const field = columns
			.map((column) => typedField(view, column))
			.find((candidate) => candidate.name === "member_number");
		expect(field).toBeDefined();
		if (!field) return;
		expect(coerceValue(field, null)).toBeNull();
		expect(toPayload([field], { member_number: null })).toEqual({
			member_number: null,
		});
	});

	test("formulir ubah memuat rincian sebelum mengisi nilai", () => {
		const source = read("lib/app/data/DynamicModuleView.svelte");
		expect(source).toContain(
			"await httpApiAdapter.getRow(activeView.table, id)",
		);
		expect(source).toContain("formValues = initialValues(sections, source);");
	});
});

describe("state tampilan data", () => {
	test("tampilan generik menyediakan state kosong, memuat, dan gagal", () => {
		const source = read("lib/app/data/DynamicModuleView.svelte");
		expect(source).toContain("<EmptyState");
		expect(source).toContain("<LoadingState");
		expect(source).toContain("<ErrorState");
	});

	test("state galat menawarkan tindakan ulang", () => {
		expect(read("lib/app/data/DynamicModuleView.svelte")).toContain(
			"onRetry={loadView}",
		);
	});
});

describe("nama yang dapat diakses", () => {
	const FILES = [
		...new Set([
			...Object.values(KIT),
			"../../../packages/ui/src/ContextSwitcher.svelte",
			"lib/app/data/ActionDialog.svelte",
			"lib/app/data/RecordDetail.svelte",
			"lib/app/data/TypedInput.svelte",
		]),
	];

	test.each(FILES)("%s: tombol tanpa teks wajib punya aria-label", (file) => {
		const source = read(file);
		const unnamed: string[] = [];
		for (const match of source.matchAll(
			/<button\b([^>]*)>([\s\S]*?)<\/button>/g,
		)) {
			const attributes = match[1];
			const text = match[2]
				.replace(/<[^>]*>/g, "")
				.replace(/\{\/\*[\s\S]*?\*\/\}/g, "")
				.trim();
			if (text.length > 0) continue;
			if (/aria-label=/.test(attributes) || /aria-labelledby=/.test(attributes))
				continue;
			unnamed.push(match[0].slice(0, 60).replace(/\s+/g, " "));
		}
		expect(unnamed).toEqual([]);
	});

	test.each(FILES)("%s: kontrol interaktif memakai elemen semantik", (file) => {
		const source = read(file);
		expect(source).not.toMatch(/<div[^>]*\bonclick=/);
	});
});

/** Priority modules must have a list, a write form, and a way to change status. */
describe("modul prioritas", () => {
	const PRIORITY = [
		"academic",
		"elearning",
		"cbt",
		"library",
		"counseling",
		"student_affairs",
		"discipline",
		"evote",
		"boarding",
	];
	// Kertas suara e-vote sengaja tidak punya tampilan data (rahasia pemilih).
	const NO_UI = new Set([
		"saf_evote_ballots",
		// Shown by their own screens: the subject catalog and billing items.
		"edu_subject_adoptions",
		// Read and graded in the panel of the exam result.
		"cbt_attempt_answers",
		// School days and teacher days are set on the timetable board.
		"edu_timetable_settings",
		"mod_billing_items",
		"mod_billing_runs",
	]);
	// Statuses set by special server flows, not list forms/actions:
	// CBT is graded/timed out on the server,
	// LMS submissions are graded through `PATCH /submissions/{id}/grade`.
	const SERVER_STATUS = new Set(["cbt_student_attempts", "lms_submissions"]);
	const workflowTables = new Set(Object.keys(ACTIONS));

	test("setiap modul prioritas punya daftar dan form tulis", () => {
		const missing = PRIORITY.filter((code) => {
			const module = MODULES.find((candidate) => candidate.code === code);
			if (!module) return true;
			const visible = module.views.filter((view) => !view.hidden);
			return (
				!visible.some((view) => !view.custom) ||
				!visible.some((view) => view.write && !view.readonly)
			);
		});
		expect(missing).toEqual([]);
	});

	test("setiap tabel modul prioritas punya tampilan atau tab anak", () => {
		const covered = new Set<string>();
		for (const module of MODULES) {
			for (const view of module.views) {
				covered.add(view.table);
				if (Array.isArray(view.children)) {
					for (const child of view.children) covered.add(child.table);
				}
			}
		}
		const missing = PRIORITY.flatMap((code) =>
			Object.values(SCHEMA)
				.filter((table) => table.module === code && !NO_UI.has(table.name))
				.filter((table) => !covered.has(table.name))
				.map((table) => `${code}: ${table.name}`),
		);
		expect(missing).toEqual([]);
	});

	test("setiap kolom status modul prioritas dapat diubah lewat form atau aksi", () => {
		const blocked = PRIORITY.flatMap((code) =>
			Object.values(SCHEMA)
				.filter((table) => table.module === code)
				.filter((table) =>
					table.columns.some(
						(column) => column.name === "status" || column.name === "stage",
					),
				)
				.filter((table) => {
					if (SERVER_STATUS.has(table.name)) return false;
					if (workflowTables.has(table.name)) return false;
					return !MODULES.some((module) =>
						module.views.some(
							(view) =>
								view.table === table.name &&
								(view.custom !== undefined
									? true
									: Boolean(view.write) &&
										!view.readonly &&
										!view.fields?.status?.readonly &&
										!view.fields?.stage?.readonly),
						),
					);
				})
				.map((table) => `${code}: ${table.name}`),
		);
		expect(blocked).toEqual([]);
	});
});

/** Guardian & student portals, and the notification center. */
describe("portal dan notifikasi", () => {
	test("setiap tautan portal punya rute isi", () => {
		const nav = read("lib/app/shell/liveNav.ts");
		const routes = read("lib/app/shell/portalRoutes.ts");
		const hrefs = [
			...nav.matchAll(
				/href: (?:portalHref\()?"(\/(?:student|guardian)\/[a-z-]+)"/g,
			),
		].map((match) => match[1]);
		expect(hrefs.length).toBeGreaterThan(10);
		const missing = [...new Set(hrefs)].filter(
			(href) => !routes.includes(`"${href}":`),
		);
		expect(missing).toEqual([]);
	});

	test("preferensi kanal notifikasi disimpan di server", () => {
		const source = read("lib/app/shell/LiveNotifications.svelte");
		expect(source).toContain("updateNotificationPreferences");
		expect(source).toContain("listNotificationPreferences");
	});
});

/** Bootstrap mobile, kebijakan fitur, kanal OTA, kapabilitas. */
describe("aplikasi mobile", () => {
	test("halaman admin mengatur kebijakan fitur dan kanal OTA", () => {
		const page = read("routes/mobile/+page.svelte");
		expect(page).toContain("mobileFeaturePolicies");
		expect(page).toContain("mobileOtaChannels");
		expect(page).toContain("deleteMobileOtaChannel");
	});

	const mobileRoot = existsSync(
		join(SRC, "../../../apps/mobile/lib/bootstrap.ts"),
	)
		? "../../../apps/mobile"
		: "../../../../../edutren-mobile";
	const hasMobileRepo = existsSync(join(SRC, mobileRoot, "lib/bootstrap.ts"));

	test.skipIf(!hasMobileRepo)(
		"aplikasi memakai bootstrap bertanda tangan dan melaporkan kapabilitas",
		() => {
			const bootstrap = read(`${mobileRoot}/lib/bootstrap.ts`);
			const config = read(`${mobileRoot}/app.config.ts`);
			const portal = read(`${mobileRoot}/app/index.tsx`);
			expect(bootstrap).toContain("/mobile/bootstrap");
			expect(bootstrap).toContain("manifest.kid");
			expect(bootstrap).toContain("capabilities");
			expect(bootstrap).toContain("install_id");
			expect(config).toContain("mobileCapabilities");
			expect(config).toContain("codeSigningCertificate");
			expect(portal).toContain("loadBootstrap");
			expect(portal).toContain("manifestData?.screens");
		},
	);

	const manifest = JSON.parse(
		read("../../../../backend/crates/edutren-identity/src/mobile_manifest.json"),
	) as { screens: { feature: string }[] };

	test("setiap layar aplikasi dapat diatur dari halaman admin", () => {
		const page = read("routes/mobile/+page.svelte");
		for (const { feature } of manifest.screens)
			expect(page).toContain(`["${feature}", `);
	});

	test.skipIf(!hasMobileRepo)(
		"salinan manifest di repo aplikasi sama dengan yang dikirim server",
		() => {
			expect(
				JSON.parse(read(`${mobileRoot}/lib/fixtures/mobile_manifest.json`)),
			).toEqual(manifest);
		},
	);
});

/**
 * K-53 P1-2: no raw `fetch("/api/v1…")` calls in the real client code.
 * All API access goes through `session.client` (typed client, centralized 401 refresh).
 * Exceptions: the server proxy `routes/api/[...path]` and `lib/server/*` (server-side
 * code that uses the internal address).
 */
describe("akses API lewat klien tipe-aman (K-53 P1-2)", () => {
	test("tidak ada fetch(/api/v1) mentah di routes dan lib/app", () => {
		const offenders: string[] = [];
		const walk = (dir: string) => {
			for (const entry of readdirSync(join(SRC, dir), {
				withFileTypes: true,
			})) {
				const path = `${dir}/${entry.name}`;
				if (entry.isDirectory()) {
					if (path === "routes/api") continue;
					walk(path);
				} else if (
					(entry.name.endsWith(".svelte") || entry.name.endsWith(".ts")) &&
					!entry.name.endsWith(".test.ts")
				) {
					const source = readFileSync(join(SRC, path), "utf8");
					for (const match of source.matchAll(
						/fetch\(\s*[`"']\/api\/v1[^`"')]*[`"']/g,
					)) {
						offenders.push(`${path}: ${match[0]}`);
					}
					if (/\bfetch\(\s*`\/api\/v1\$\{/.test(source)) {
						offenders.push(`${path}: fetch(\`/api/v1\${...}\`)`);
					}
				}
			}
		};
		walk("routes");
		walk("lib/app");
		walk("lib/modules");
		expect(offenders).toEqual([]);
	});
});

/**
 * K-53 P1-3: form controls use the shared classes in `lib/shared/ui/form/control.ts`,
 * not the long `min-h-11 w-full rounded-md border border-slate-300 …` class string that
 * used to be copied in dozens of places.
 */
describe("kelas kontrol form bersama (K-53 P1-3)", () => {
	test("tidak ada kelas kontrol panjang yang disalin di rute/lib nyata", () => {
		const offenders: string[] = [];
		const walk = (dir: string) => {
			for (const entry of readdirSync(join(SRC, dir), {
				withFileTypes: true,
			})) {
				const path = `${dir}/${entry.name}`;
				if (entry.isDirectory()) {
					if (path === "routes/api") continue;
					walk(path);
				} else if (
					entry.name.endsWith(".svelte") &&
					!entry.name.endsWith(".test.ts")
				) {
					const source = readFileSync(join(SRC, path), "utf8");
					if (
						/class="[^"]*min-h-11 w-full rounded-md border border-slate-300/.test(
							source,
						)
					) {
						offenders.push(path);
					}
				}
			}
		};
		walk("routes");
		walk("lib/app");
		walk("lib/modules");
		expect(offenders).toEqual([]);
	});

	test("format tanggal/angka memakai lib/shared/core/format", () => {
		// Already there before these folders were checked (they sat outside lib/app until the
		// move to lib/modules). Fix them in their own task; the list may only shrink.
		const known = new Set([
			"lib/modules/governance/id-cards/design.ts",
			"lib/modules/governance/id-cards/CardPrintSheet.svelte",
			"lib/modules/governance/letters/LetterEditor.svelte",
			"lib/modules/education/report-cards/ReportCardPaper.svelte",
		]);
		const offenders: string[] = [];
		const walk = (dir: string) => {
			for (const entry of readdirSync(join(SRC, dir), {
				withFileTypes: true,
			})) {
				const path = `${dir}/${entry.name}`;
				if (entry.isDirectory()) {
					if (path === "routes/api") continue;
					walk(path);
				} else if (
					(entry.name.endsWith(".svelte") || entry.name.endsWith(".ts")) &&
					!entry.name.endsWith(".test.ts") &&
					path !== "lib/shared/core/format.ts" &&
					path !== "lib/shared/ui/form/MoneyInput.svelte"
				) {
					const source = readFileSync(join(SRC, path), "utf8");
					if (
						/toLocale(?:Date|Time)?String?\(\s*"id-ID"|new Intl\.(NumberFormat|DateTimeFormat)\(\s*"id-ID"/.test(
							source,
						)
					) {
						offenders.push(path);
					}
				}
			}
		};
		walk("routes");
		walk("lib/app");
		walk("lib/modules");
		walk("lib/shared");
		// The rupiah format inside MoneyInput uses Intl for money input (not dates);
		// that file is excluded above.
		expect(offenders.filter((path) => !known.has(path))).toEqual([]);
		expect([...known].filter((path) => !offenders.includes(path))).toEqual([]);
	});
});
