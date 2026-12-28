import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import {
	accountChoices,
	changedKeys,
	JOURNAL_ACCOUNTS,
	missingAccounts,
} from "./journalAccounts";

describe("akun jurnal otomatis", () => {
	test("memuat setiap kunci yang dikenal server", () => {
		const source = readFileSync(
			`${import.meta.dir}/../../../../../../../../../backend/crates/modules/mod-accounting/src/lib.rs`,
			"utf8",
		);
		const list = /MAPPING_KEYS: &\[&str\] = &\[([^\]]+)\]/.exec(source)?.[1];
		const keys = [...(list ?? "").matchAll(/"([A-Z_]+)"/g)].map((m) => m[1]);
		expect(keys.length).toBeGreaterThan(5);
		expect(JOURNAL_ACCOUNTS.map((item) => item.key).sort()).toEqual(
			keys.sort() as string[],
		);
	});

	test("yang kosong, yang berubah, dan pilihan yang cocok", () => {
		const stored = { CASH: "a" };
		expect(missingAccounts(stored)).toHaveLength(JOURNAL_ACCOUNTS.length - 1);
		expect(changedKeys(stored, { CASH: "a", REVENUE: "b" })).toEqual([
			"REVENUE",
		]);
		const accounts = [
			{ id: "a", code: "1", name: "Kas", category: "ASSET" },
			{ id: "b", code: "4", name: "Jasa", category: "REVENUE" },
			{ id: "c", code: "5", name: "Gaji", category: "EXPENSE" },
		];
		const cash = JOURNAL_ACCOUNTS[0];
		if (!cash) throw new Error("tanpa akun");
		const ids = (current?: string) =>
			accountChoices(accounts, cash, current).map((a) => a.id);
		expect(ids()).toEqual(["a"]);
		expect(ids("c")).toEqual(["a", "c"]);
	});
});
