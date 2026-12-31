import { describe, expect, test } from "bun:test";
import { MODULES } from "../../modules/index";
import { actionsFor, actionsForRow } from "../actions";
import { endpointForTable, writeEndpointForTable } from "../adapter";
import { childForm, childView } from "./childForm";
import { SHEETS } from "../customScreens";
import {
	holds,
	mayRead,
	maySave,
	type Rights,
	writePermissions,
} from "./writeAccess";

const role = (...permissions: string[]): Rights => ({
	isSuperadmin: false,
	permissions,
	enabledModules: [],
});
const TEACHER = role(
	"ACADEMIC_READ",
	"ACADEMIC_WRITE",
	"TEACHING_READ",
	"TEACHING_WRITE",
);
const OFFICE = role("ACADEMIC_READ", "ACADEMIC_WRITE");
const COUNSELOR = role("COUNSELING_READ", "COUNSELING_WRITE");
const STORE = role("STORE_SELL", "STORE_MANAGE");

/** What staff fill in themselves, and who does. */
const STAFF: [Rights, string[]][] = [
	[
		TEACHER,
		[
			"rpt_cocurricular",
			"rpt_extracurricular_grades",
			"pst_kitab_progress",
			"pst_room_inspections",
			"pst_tahfidz_exams",
			"pst_halaqah_members",
			"pt_academic_leaves",
			"pt_tracer_studies",
			"crs_sessions",
			"crs_session_attendance",
		],
	],
	[
		COUNSELOR,
		[
			"bk_referrals",
			"bk_behavior_contracts",
			"bk_classical_services",
			"bk_anecdotal_notes",
		],
	],
	[
		STORE,
		["pos_categories", "pos_suppliers", "pos_purchases", "pos_purchase_items"],
	],
];

describe("siapa yang boleh menyimpan", () => {
	test("petugasnya sendiri bisa menambah, mengubah, dan menghapus", () => {
		for (const [rights, tables] of STAFF)
			for (const table of tables)
				for (const method of ["post", "patch", "delete"] as const) {
					const endpoint = writeEndpointForTable(table, undefined, method);
					expect(`${method} ${table}: ${endpoint}`).toBe(
						`${method} ${table}: ${endpointForTable(table)}`,
					);
					expect(maySave(rights, table, endpoint, method), `${method} ${table}`).toBe(true);
				}
	});

	test("pengelola toko mengatur produk dan outlet, kasir membuka shift", () => {
		for (const table of ["pos_products", "pos_outlets"])
			for (const method of ["post", "patch"] as const)
				expect(
					maySave(STORE, table, writeEndpointForTable(table, "pos", method), method),
					`${method} ${table}`,
				).toBe(true);
		const cashier = role("STORE_SELL", "SELF_SERVICE");
		expect(maySave(cashier, "pos_shifts", endpointForTable("pos_shifts"))).toBe(
			true,
		);
		expect(
			maySave(cashier, "pos_products", endpointForTable("pos_products")),
		).toBe(false);
	});

	test("petugas lain tidak melihat tombolnya", () => {
		expect(
			maySave(TEACHER, "bk_referrals", endpointForTable("bk_referrals")),
		).toBe(false);
		expect(
			maySave(COUNSELOR, "pos_purchases", endpointForTable("pos_purchases")),
		).toBe(false);
	});

	test("data induk tetap milik pengelola, jalur umum mengikuti petugasnya", () => {
		expect(
			maySave(
				{ ...TEACHER, roleCode: "TEACHER" },
				"mod_students",
				endpointForTable("mod_students"),
			),
		).toBe(false);
		const rows = "/api/v1/rows/accounting/mod_accounts/{id}";
		expect(writePermissions("mod_accounts", rows, "patch")).toEqual([
			"FINANCE_WRITE",
		]);
		expect(maySave(role("FINANCE_WRITE"), "mod_accounts", rows, "patch")).toBe(
			true,
		);
		expect(maySave(TEACHER, "mod_accounts", rows, "patch")).toBe(false);
	});

	test("izin yang belum dimuat tidak menyembunyikan tombol", () => {
		expect(holds(role(), "MANAGE")).toBe(true);
	});
});

describe("nilai dan jawaban ujian (K-82)", () => {
	test("tata usaha tidak membaca atau mengisinya, guru bisa", () => {
		for (const table of ["rpt_cocurricular", "pst_kitab_progress"]) {
			expect(maySave(OFFICE, table, endpointForTable(table)), table).toBe(
				false,
			);
			expect(maySave(TEACHER, table, endpointForTable(table)), table).toBe(
				true,
			);
		}
		expect(mayRead(OFFICE, "cbt_student_attempts")).toBe(false);
		expect(mayRead(TEACHER, "cbt_student_attempts")).toBe(true);
		expect(mayRead(OFFICE, "edu_study_group_memberships")).toBe(true);
	});

	test("tab yang ditutup sama dengan layar yang ditutup", () => {
		const views = MODULES.flatMap((module) => module.views);
		const teaching = (read: unknown) => [read].flat().includes("TEACHING_READ");
		for (const view of views.filter(({ read }) => teaching(read)))
			expect(mayRead(OFFICE, view.table), `${view.module}/${view.key}`).toBe(
				false,
			);
		for (const child of views.flatMap((view) => view.children ?? []))
			if (!mayRead(OFFICE, child.table))
				expect(
					views
						.filter((view) => view.table === child.table && !view.hidden)
						.every((view) => teaching(view.read)),
					child.table,
				).toBe(true);
	});
});

describe("tombol pada baris", () => {
	const keys = (table: string, rights: Rights) =>
		actionsFor(table, undefined, null, rights).map(({ key }) => key);

	test("hanya pimpinan yang memutuskan cuti kuliah", () => {
		expect(keys("pt_academic_leaves", TEACHER)).toEqual([]);
		expect(keys("pt_academic_leaves", role("APPROVE"))).toEqual([
			"decide",
			"reopen",
		]);
	});

	test("tagihan hanya bisa dicicil bila modul Cicilan aktif", () => {
		const finance = role("FINANCE_READ", "FINANCE_WRITE");
		const offered = (...enabledModules: string[]) =>
			keys("mod_invoices", { ...finance, enabledModules }).includes("installments");
		expect(offered("invoicing", "installments")).toBe(true);
		expect(offered("invoicing")).toBe(false);
	});

	test("shift ditutup kasirnya sendiri, diperiksa orang lain", () => {
		const shown = (rights: Rights, status: string) => {
			const row = {
				id: "s",
				cashier_user_id: "ani",
				status,
				closing_cash_minor: 100,
			};
			return actionsForRow(
				actionsFor("pos_shifts", undefined, null, rights),
				row,
			).map(({ key }) => key);
		};
		const as = (userId: string, ...permissions: string[]) => ({
			...role(...permissions),
			userId,
		});
		const cashier = as("ani", "STORE_SELL");
		expect(shown(cashier, "OPEN")).toEqual(["close"]);
		expect(shown(cashier, "CLOSED")).toEqual(["deposit"]);
		expect(shown(as("budi", "STORE_SELL"), "OPEN")).toEqual([]);
		const manager = as("budi", "STORE_SELL", "STORE_MANAGE");
		expect(shown(manager, "OPEN")).toEqual(["close"]);
		expect(shown(manager, "CLOSED")).toEqual(["deposit", "verify"]);
		expect(shown(as("ani", "STORE_SELL", "STORE_MANAGE"), "DEPOSITED")).toEqual(
			[],
		);
		expect(shown(as("caca", "FINANCE_WRITE"), "DEPOSITED")).toEqual(["verify"]);
		expect(shown(as("caca", "FINANCE_WRITE"), "VERIFIED")).toEqual([]);
	});

	test("nilai ekskul butuh modul rapor", () => {
		expect(keys("saf_extracurriculars", TEACHER)).toEqual(["members", "grades"]);
		expect(
			keys("saf_extracurriculars", {
				...TEACHER,
				enabledModules: ["student_affairs"],
			}),
		).toEqual(["members"]);
	});
});

test("hanya pembina yang memilih peserta dan mengisi nilai ekskul", () => {
	const shown = (coached_by_me: boolean) =>
		actionsForRow(actionsFor("saf_extracurriculars", undefined, null, TEACHER), {
			id: "e",
			coached_by_me,
		}).map(({ key }) => key);
	expect(shown(true)).toEqual(["members", "grades"]);
	expect(shown(false)).toEqual([]);
});

describe("tab pada halaman rincian", () => {
	const editable = MODULES.flatMap((module) =>
		module.views.flatMap((view) =>
			(view.children || [])
				.filter((child) => child.edit)
				.map((child) => ({ child, module: view.module })),
		),
	);

	test("tab yang bisa diubah punya formulir tambah dan ubah", () => {
		expect(editable.length).toBeGreaterThanOrEqual(8);
		for (const { child, module } of editable)
			for (const method of child.create ? (["post", "patch"] as const) : (["patch"] as const)) {
				const form = childForm(child, module, null, method);
				expect(`${child.table} ${form?.view.table}`).toBe(
					`${child.table} ${childView(child, module).table}`,
				);
				expect(form?.fields.some(({ name }) => name === child.fk)).toBe(false);
			}
	});
});

test("setiap tombol isi per kelas punya dialognya", () => {
	const sheets = MODULES.flatMap(({ views }) => views).flatMap(
		({ sheet }) => sheet?.key ?? [],
	);
	expect(sheets.length).toBeGreaterThan(0);
	for (const key of sheets) expect(SHEETS[key]).toBeDefined();
});
