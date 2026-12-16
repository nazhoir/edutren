// Uji batas menu per domain (T-233): Host tanpa batas menampilkan semua modul aktif,
// sedangkan domain modul/grup hanya menampilkan anggotanya.
import { describe, expect, test } from "bun:test";

import { hostsModule } from "./hostScope";

describe("batas modul per domain (T-233)", () => {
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
