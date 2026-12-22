import { describe, expect, mock, test } from "bun:test";

mock.module("#lib", () => ({ session: {} }));

const { nestedEndpointForTable, readEndpointForTable, writeEndpointForTable } =
	await import("./adapter");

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
});
