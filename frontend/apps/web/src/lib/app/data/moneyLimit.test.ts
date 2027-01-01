import { expect, test } from "bun:test";
import { limitProblems, overLimit } from "./moneyLimit";

const saldo = { label: "Saldo dompet", minor: 25_000_00 };

test("nominal di atas saldo diberi tahu berapa saldonya", () => {
	expect(overLimit(25_000_01, saldo)).toBe("Melebihi saldo dompet Rp 25.000.");
	expect(overLimit(25_000_00, saldo)).toBeNull();
	expect(overLimit(null, saldo)).toBeNull();
	expect(overLimit(99, null)).toBeNull();
});

test("batas mengikuti isian lain, dan batas yang gagal dibaca tidak mengunci formulir", async () => {
	const fields = [
		{
			name: "amount_minor",
			limit: {
				by: ["direction"],
				read: (values: Record<string, unknown>) =>
					values.direction === "OUT" ? saldo : null,
			},
		},
		{
			name: "other_minor",
			limit: { by: [], read: () => Promise.reject(new Error("putus")) },
		},
	];
	const values = { amount_minor: 30_000_00, other_minor: 1 };
	expect(await limitProblems(fields, { ...values, direction: "IN" })).toEqual(
		{},
	);
	expect(
		Object.keys(await limitProblems(fields, { ...values, direction: "OUT" })),
	).toEqual(["amount_minor"]);
});
