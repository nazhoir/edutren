import { describe, expect, mock, test } from "bun:test";

mock.module("#lib", () => ({ session: {} }));

const {
	nestedEndpointForTable,
	opensRecordPage,
	readEndpointForTable,
	rowEndpointForTable,
	writeEndpointForTable,
} = await import("./adapter");
const { MODULES } = await import("../shared/modules/index");
const { childForm } = await import("./childForm");

describe("adapter endpoint resolution for nested {id} routes", () => {
	test("cms_pages falls back to generic rows for list/detail/write instead of literal {id}", () => {
		expect(readEndpointForTable("cms_pages", "website")).toBe(
			"/api/v1/rows/website/cms_pages",
		);
		expect(writeEndpointForTable("cms_pages", "website", "post")).toBe(
			"/api/v1/rows/website/cms_pages",
		);
		expect(writeEndpointForTable("cms_pages", "website", "patch")).toBe(
			"/api/v1/rows/website/cms_pages",
		);
		expect(nestedEndpointForTable("cms_pages", "website")).toBe(
			"/api/v1/website/websites/{id}/pages",
		);
	});

	test("mod_employee_educations falls back to generic rows without {id}", () => {
		expect(readEndpointForTable("mod_employee_educations", "employees")).toBe(
			"/api/v1/rows/employees/mod_employee_educations",
		);
		expect(
			writeEndpointForTable("mod_employee_educations", "employees", "post"),
		).toBe("/api/v1/rows/employees/mod_employee_educations");
		expect(
			nestedEndpointForTable("mod_employee_educations", "employees"),
		).toBe("/api/v1/employees/{id}/educations");
	});

	test("nested-only tables outside GENERIC_READABLE_TABLES never expose literal {id}", () => {
		for (const [table, mod] of [
			["cbt_questions", "cbt"],
			["qa_ptk_actions", "quality_assurance"],
			["repo_item_files", "repository"],
			["mod_savings_withdrawals", "wallet"],
			["core_guardianships", "students"],
		] as const) {
			const readUrl = readEndpointForTable(table, mod);
			const writeUrl = writeEndpointForTable(table, mod, "post");
			expect(readUrl?.includes("{id}") ?? false, table).toBe(false);
			expect(writeUrl?.includes("{id}") ?? false, table).toBe(false);
			expect(nestedEndpointForTable(table, mod)).toContain("{id}");
		}
	});

	test("one row is read from the module's own route, else from the generic path", () => {
		expect(rowEndpointForTable("mod_students")).toBe("/api/v1/students");
		// `/api/v1/invoicing/export` must not pass for `/api/v1/invoicing/{id}`.
		expect(rowEndpointForTable("mod_invoices")).toBe(
			"/api/v1/rows/invoicing/mod_invoices",
		);
		expect(rowEndpointForTable("edu_study_groups")).toBe(
			"/api/v1/rows/academic/edu_study_groups",
		);
		expect(rowEndpointForTable("mod_journals")).toBeNull();
	});

	test("every view with child tabs or a detail panel opens its record page", () => {
		const views = MODULES.flatMap((mod) => mod.views).filter(
			(view) =>
				!view.hidden &&
				((view.children && view.children.length > 0) || view.detailPanel),
		);
		expect(views.length).toBeGreaterThan(50);
		for (const view of views) expect(opensRecordPage(view), view.key).toBe(true);
	});

	test("a child tab marked `create` has an add form the server accepts", () => {
		for (const mod of MODULES)
			for (const view of mod.views)
				for (const child of view.children || [])
					if (child.create)
						expect(
							childForm(child, view.module)?.fields.length ?? 0,
							`${mod.code}/${view.key} > ${child.table}`,
						).toBeGreaterThan(0);
	});
});
