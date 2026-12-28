import { describe, expect, test } from "bun:test";
import {
	ACTIONS,
	type ActionField,
	actionBody,
	missingFields,
} from "./actions";

const field = (
	name: string,
	kind: ActionField["kind"],
	required = false,
): ActionField => ({ name, label: name, kind, required });

describe("isian dialog aksi", () => {
	const fields = [
		field("amount_minor", "money", true),
		field("expires_at", "datetime"),
		field("reason", "textarea"),
	];

	test("tanggal, angka, dan pilihan kosong dikirim sebagai null; teks tetap teks", () => {
		expect(
			actionBody(fields, { amount_minor: 0, expires_at: "", reason: "" }),
		).toEqual({ amount_minor: 0, expires_at: null, reason: "" });
	});

	test("isian wajib yang kosong disebut namanya sebelum dikirim", () => {
		expect(
			missingFields(fields, { amount_minor: "", expires_at: "", reason: "" }),
		).toEqual({ amount_minor: "amount_minor wajib diisi." });
		expect(missingFields(fields, { amount_minor: 0 })).toEqual({});
		expect(
			missingFields([field("active", "switch", true)], { active: false }),
		).toEqual({});
	});
});

describe("row actions per module group", () => {
	test("a table belongs to one group only", async () => {
		const { readdirSync, readFileSync } = await import("node:fs");
		const { join } = await import("node:path");
		const root = join(import.meta.dir, "../modules");
		const owners = new Map<string, string[]>();
		for (const group of readdirSync(root, { withFileTypes: true })) {
			if (!group.isDirectory()) continue;
			let source: string;
			try {
				source = readFileSync(join(root, group.name, "actions.ts"), "utf8");
			} catch {
				continue;
			}
			for (const [, table] of source.matchAll(/^\t([a-z_0-9]+): \[/gm))
				owners.set(table, [...(owners.get(table) ?? []), group.name]);
		}
		const twice = [...owners].filter(([, groups]) => groups.length > 1);
		expect(twice).toEqual([]);
		expect(owners.size).toBe(Object.keys(ACTIONS).length);
	});
});
