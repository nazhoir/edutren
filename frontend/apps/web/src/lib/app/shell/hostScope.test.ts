// Tests the per-domain menu limit: a Host without a limit shows all active modules,
// while a module/group domain only shows its members.
import { describe, expect, test } from "bun:test";

import { hostsModule } from "./hostScope";

describe("batas modul per domain", () => {
	test("Host tanpa batas menerima semua modul", () => {
		expect(hostsModule(undefined, "invoicing")).toBe(true);
		expect(hostsModule([], "invoicing")).toBe(true);
	});

	test("domain modul hanya menerima modul itu", () => {
		expect(hostsModule(["invoicing"], "invoicing")).toBe(true);
		expect(hostsModule(["invoicing"], "students")).toBe(false);
	});

	test("domain grup menerima semua anggotanya", () => {
		const group = ["students", "employees", "academic"];
		expect(group.filter((code) => hostsModule(group, code))).toEqual(group);
		expect(hostsModule(group, "invoicing")).toBe(false);
	});
});
