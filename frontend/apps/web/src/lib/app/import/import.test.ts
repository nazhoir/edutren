import { describe, expect, test } from "bun:test";
import { EdutrenApiError } from "@edutren/api-client";
import { MODULES, viewForTable } from "../../modules/index";
import { type AccessSession, importBlocked } from "./access";
import { type ImportColumn, importColumns, missingRequired } from "./columns";
import {
	type ReferenceList,
	referenceMatcher,
	referenceOptions,
} from "./references";
import {
	checkOnServer,
	type ImportSession,
	loadReferences,
	storeRows,
} from "./run";
import {
	type ImportPlan,
	type ImportRow,
	importPlan,
	NOTE_HEADER,
	parseSheet,
} from "./sheet";
import { IMPORT_SPECS, questionRequest } from "./specs";
import { buildTemplate } from "./template";
import { convertCell, parseNumber } from "./values";
import { type ReadCell, readWorkbook, writeWorkbook } from "./xlsx";

const CATEGORIES = [
	null,
	"FORMAL",
	"PESANTREN",
	"DINIYAH",
	"NON_FORMAL",
	"HIGHER_ED",
];
const views = MODULES.flatMap((m) => m.views);

function planFor(table: string): ImportPlan {
	const view = views.find((v) => v.table === table && !v.custom && !v.readonly);
	const plan = importPlan(view ?? viewForTable(table)?.view, "FORMAL");
	if (!plan) throw new Error(`no plan for ${table}`);
	return plan;
}

const list = (table: string, names: string[]): ReferenceList => ({
	table,
	title: table,
	options: names.map((label, i) => ({ id: `${table}-${i}`, label, hint: "" })),
});

const sheetOf = (rows: (string | number)[][]) =>
	readWorkbook(writeWorkbook([{ name: "Data", columns: [], rows }]));

describe("every listed table", () => {
	for (const table of Object.keys(IMPORT_SPECS)) {
		test(table, () => {
			const own = views.filter((v) => v.table === table && !v.readonly);
			expect(own.length).toBeGreaterThan(0);
			const spec = IMPORT_SPECS[table];
			const plain = own.filter((v) => !v.custom);
			// Some columns exist only for some kinds of institution (NISN, NIDN).
			const names = new Set<string>();
			for (const view of plain) {
				for (const category of CATEGORIES) {
					expect(importPlan(view, category)).not.toBeNull();
					expect(missingRequired(view, category)).toEqual([]);
					const columns = importColumns(view, category);
					expect(columns.length).toBeGreaterThan(0);
					for (const column of columns) names.add(column.name);
					const labels = columns.map((c) => c.label.toLowerCase());
					expect(new Set(labels).size).toBe(labels.length);
				}
			}
			if (plain.length) {
				for (const name of [
					...(spec.fields ?? []),
					...(spec.unique ?? []),
					...(spec.require ?? []),
				]) {
					expect(names).toContain(name);
				}
			}
			for (const other of IMPORT_SPECS[table].related ?? []) {
				expect(Object.keys(IMPORT_SPECS)).toContain(other);
			}
		});
	}
});

describe("cell values", () => {
	const column = (extra: Partial<ImportColumn>): ImportColumn => ({
		name: "x",
		label: "X",
		kind: "text",
		required: false,
		...extra,
	});
	const context = { reference: () => ({ problem: "unknown" }) as const };
	const run = (extra: Partial<ImportColumn>, cell: ReadCell) =>
		convertCell(column(extra), cell, context);

	test("numbers written the Indonesian way", () => {
		expect(parseNumber("1.500.000", false)).toBe(1_500_000);
		expect(parseNumber("Rp 1.500.000,-", false)).toBe(1_500_000);
		expect(parseNumber("7,5", true)).toBe(7.5);
		expect(parseNumber("1.234,5", true)).toBe(1234.5);
		expect(parseNumber("sepuluh", false)).toBeNull();
	});
	test("money is sent in cents", () => {
		expect(run({ kind: "money" }, { value: "150.000" })).toEqual({
			value: 15_000_000,
		});
	});
	test("dates are day first, in text and as Excel dates", () => {
		for (const value of ["03/02/2010", "3-2-2010", "3 Februari 2010"]) {
			expect(run({ kind: "date" }, { value })).toEqual({ value: "2010-02-03" });
		}
		expect(run({ kind: "date" }, { value: 40_212, date: true })).toEqual({
			value: "2010-02-03",
		});
		expect(run({ kind: "date" }, { value: "31/02/2010" })).toHaveProperty(
			"error",
		);
		expect(run({ kind: "date" }, { value: 2010 })).toHaveProperty("error");
	});
	test("time and date-time", () => {
		expect(run({ kind: "time" }, { value: "7.30" })).toEqual({
			value: "07:30",
		});
		expect(run({ kind: "time", minutes: true }, { value: 0.3125 })).toEqual({
			value: 450,
		});
		expect(run({ kind: "datetime" }, { value: "31/12/2026 07:30" })).toEqual({
			value: "2026-12-31T00:30:00.000Z",
		});
	});
	test("a NIK rounded by Excel is refused, not stored wrong", () => {
		expect(run({}, { value: 3512150312100001 })).toHaveProperty("error");
	});
});

describe("form defaults", () => {
	test("computed defaults and FALSE are values, not text", () => {
		const fallback = (table: string, name: string) =>
			planFor(table).columns.find((c) => c.name === name)?.fallback;
		expect(fallback("saf_discipline_points", "recorded_on")).toMatch(
			/^\d{4}-\d{2}-\d{2}$/,
		);
		expect(fallback("pos_products", "is_consignment")).toBe(false);
	});
});

describe("references", () => {
	test("same names stay distinguishable and ambiguous text is refused", () => {
		const options = referenceOptions([
			{ id: "a", full_name: "Budi", hint: "G-01" },
			{ id: "b", full_name: "Budi", hint: "G-02" },
			{ id: "c", full_name: "Siti", hint: "Guru" },
		]);
		expect(options.map((o) => o.label)).toEqual([
			"Budi (G-01)",
			"Budi (G-02)",
			"Siti",
		]);
		const find = referenceMatcher(options);
		expect(find("budi  (g-02)")).toEqual({ id: "b" });
		expect(find("G-01")).toEqual({ id: "a" });
		expect(find("Budi")).toEqual({ problem: "ambiguous" });
		expect(find("Guru")).toEqual({ problem: "unknown" });
	});
});

describe("template and filled file", () => {
	test("every template opens again with its own columns", () => {
		for (const table of Object.keys(IMPORT_SPECS)) {
			const plan = planFor(table);
			const book = readWorkbook(
				buildTemplate(plan, { title: table, workspace: "Uji", references: [] }),
			);
			expect(book.sheets.map((s) => s.name).slice(0, 2)).toEqual([
				"Panduan",
				"Data",
			]);
			// Empty on purpose: the header is recognized, only the rows are missing.
			expect(() => parseSheet(plan, book, [])).toThrow("belum berisi data");
		}
	});

	const plan = planFor("core_guardianships");
	const refs = [list("mod_students", ["Siti Contoh", "Budi"])];
	const header = [
		"Siswa *",
		"NIK wali *",
		"Nama wali *",
		"Tanggal lahir wali *",
		"Catatan",
	];

	test("rows are checked, and the correction file can be uploaded again", () => {
		const parsed = parseSheet(
			plan,
			sheetOf([
				header,
				["siti contoh", "3512150312800001", "Ahmad", "31/12/1980", "x"],
				[],
				["Tidak Ada", "123", "", "1/2/1980", ""],
			]),
			refs,
		);
		expect(parsed.ignored).toEqual(["Catatan"]);
		expect(parsed.rows.map((r) => r.line)).toEqual([2, 4]);
		expect(parsed.rows[0]).toMatchObject({
			path: "/api/v1/students/guardians",
			body: {
				student_id: "mod_students-0",
				relation: "WALI",
				nik: "3512150312800001",
				full_name: "Ahmad",
				birth_date: "1980-12-31",
			},
			issues: [],
		});
		expect(parsed.rows[1].issues.map((i) => i.column)).toEqual([
			"Siswa",
			"NIK wali",
			"Nama wali",
		]);

		const correction = readWorkbook(
			buildTemplate(plan, {
				title: "Wali",
				workspace: "Uji",
				references: refs,
				rows: [parsed.rows[1]],
			}),
		);
		expect(correction.sheets[0].name).toBe("Data");
		expect(correction.sheets[0].rows[0]?.at(-1)?.value).toBe(NOTE_HEADER);
		const again = parseSheet(plan, correction, refs);
		expect(again.ignored).toEqual([]);
		expect(again.rows[0].issues).toHaveLength(3);
	});

	test("a missing required column names the column", () => {
		expect(() =>
			parseSheet(
				plan,
				sheetOf([
					["Siswa", "Nama wali"],
					["Budi", "A"],
				]),
				refs,
			),
		).toThrow("NIK wali");
	});

	test("a value repeated in one file points at the first row", () => {
		const subjects = planFor("edu_subjects");
		const code = subjects.columns.find(
			(c) => c.name === "code",
		) as ImportColumn;
		const titles = subjects.columns
			.filter((c) => c.required || c === code)
			.map((c) => c.label);
		const row = titles.map((t) => (t === code.label ? "MTK" : "Isi"));
		const { rows } = parseSheet(subjects, sheetOf([titles, row, row]), []);
		expect(rows[1].issues.map((i) => i.message)).toContain(
			"Sama dengan baris 2 di berkas ini.",
		);
	});
});

describe("sending", () => {
	const makeRows = (count: number): ImportRow[] =>
		Array.from({ length: count }, (_, i) => ({
			line: i + 2,
			cells: [],
			path: "/api/v1/x",
			body: { n: i },
			issues: [],
			key: `k${i}`,
		}));
	type Call = { path: string; key: string; body: Record<string, unknown> };
	function sessionWith(
		reply: (call: Call) => { status: number; data: unknown },
	) {
		const calls: Call[] = [];
		const session = {
			enabledModules: [],
			client: {
				apiList: async () => ({}),
				apiWrite: async (path: string, init?: RequestInit) => {
					const call = {
						path,
						key: new Headers(init?.headers).get("idempotency-key") ?? "",
						body: JSON.parse(String(init?.body)),
					};
					calls.push(call);
					return reply(call);
				},
			},
		} as unknown as ImportSession;
		return { session, calls };
	}
	const refused = (status: number, code = "X") =>
		new EdutrenApiError(status, { code, message: "Ditolak." } as never);

	test("batches of 500; the server's problems land on the right row", async () => {
		const { session, calls } = sessionWith(() => ({
			status: 200,
			data: {
				inserted_rows: 0,
				issues:
					calls.length === 2
						? [{ line: 3, field: "nik", message: "NIK sudah terdaftar." }]
						: [],
			},
		}));
		const rows = makeRows(700);
		await checkOnServer(session, planFor("mod_students"), rows);
		expect(calls.map((c) => (c.body.rows as unknown[]).length)).toEqual([
			500, 200,
		]);
		expect(calls[0].path).toBe("/api/v1/students/import?dry_run=true");
		expect(rows.filter((r) => r.issues.length)).toEqual([rows[502]]);
	});

	test("a lost connection leaves the remaining batches unsent", async () => {
		const { session } = sessionWith((call) => {
			if (call.key.startsWith("k500")) throw new Error("Jaringan terputus.");
			return { status: 200, data: { inserted_rows: 500, issues: [] } };
		});
		const result = await storeRows(
			session,
			planFor("mod_students"),
			makeRows(1200),
		);
		expect(result.stored).toHaveLength(500);
		expect(result.unsent).toHaveLength(700);
		expect(result.stopped).toBe("Jaringan terputus.");
	});

	test("row by row: refused rows do not hold back the others", async () => {
		const { session, calls } = sessionWith((call) => {
			if (call.body.n === 1) throw refused(422);
			return { status: call.body.n === 2 ? 202 : 201, data: {} };
		});
		const result = await storeRows(session, planFor("edu_rooms"), makeRows(6));
		expect(result.stored).toHaveLength(4);
		expect(result.pending.map((r) => r.key)).toEqual(["k2"]);
		expect(result.failed.map((r) => r.key)).toEqual(["k1"]);
		expect(result.stopped).toBeUndefined();
		expect(calls.map((c) => c.key).sort()).toEqual([
			"k0",
			"k1",
			"k2",
			"k3",
			"k4",
			"k5",
		]);
	});

	test("an expired session stops, and no row is lost from the outcome", async () => {
		const { session } = sessionWith((call) => {
			if ((call.body.n as number) >= 10) throw refused(401);
			return { status: 201, data: {} };
		});
		const result = await storeRows(session, planFor("edu_rooms"), makeRows(50));
		expect(result.stopped).toBe("Ditolak.");
		const all = [result.stored, result.unsent, result.failed].flat();
		expect(new Set(all).size).toBe(50);
		expect(all).toHaveLength(50);
	});

	test("reference lists follow the cursor and explain an inactive module", async () => {
		const queries: string[] = [];
		const plan = planFor("core_guardianships");
		const session = {
			enabledModules: ["students"],
			client: {
				apiList: async (_path: string, query: string) => {
					queries.push(query);
					return query.includes("cursor")
						? { data: [{ id: "2", full_name: "B" }], meta: {} }
						: {
								data: [{ id: "1", full_name: "A" }],
								meta: { next_cursor: "c" },
							};
				},
			},
		} as unknown as ImportSession;
		const [students] = await loadReferences(session, plan);
		expect(students.options.map((o) => o.label)).toEqual(["A", "B"]);
		expect(queries).toHaveLength(2);
		const [inactive] = await loadReferences(
			{ ...session, enabledModules: [] },
			plan,
		);
		expect(inactive.problem).toContain("belum aktif");
	});
});

describe("exam questions", () => {
	const base = { bank_id: "b", question_type: "SINGLE_CHOICE", prompt: "?" };
	test("choices and key", () => {
		expect(
			questionRequest({ ...base, option_a: "1", option_b: "2", correct: "b" }),
		).toMatchObject({
			path: "/api/v1/cbt/banks/b/questions",
			body: { options: ["1", "2"], answer_key: { correct: "B" } },
		});
		expect(
			questionRequest({ ...base, option_a: "1", option_c: "3", correct: "C" }),
		).toHaveProperty("errors.option_a");
		expect(
			questionRequest({ ...base, option_a: "1", option_b: "2", correct: "D" }),
		).toHaveProperty("errors.correct");
	});
});

describe("who may import", () => {
	const session = (extra: Partial<AccessSession> = {}): AccessSession => ({
		enabledModules: MODULES.map((m) => m.code),
		permissions: ["MANAGE"],
		isSuperadmin: false,
		activeContext: { institution_category: "FORMAL", scope_type: "TENANT" },
		featureAccess: () => undefined,
		...extra,
	});
	const view = planFor("mod_students").view;
	test("follows the add button", () => {
		expect(importBlocked(session(), "students", view)).toBeNull();
		for (const extra of [
			{ permissions: ["READ"] },
			{ featureAccess: () => false },
			{ enabledModules: [] },
		]) {
			expect(importBlocked(session(extra), "students", view)).toBeString();
		}
	});
});
