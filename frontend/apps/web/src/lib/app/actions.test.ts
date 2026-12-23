import { describe, expect, test } from "bun:test";
import { type ActionField, actionBody, missingFields } from "./actions";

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
