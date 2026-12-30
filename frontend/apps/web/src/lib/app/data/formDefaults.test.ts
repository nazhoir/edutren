import { expect, test } from "bun:test";
import { initialValues, type TypedField } from "./form";

/** One visible field with only what `initialValues` reads. */
function field(name: string, kind: string, initial?: string): TypedField {
	return {
		name,
		column: { name, kind, default: null },
		initial,
	} as unknown as TypedField;
}

const today = new Date(Date.now() + 7 * 3_600_000).toISOString().slice(0, 10);
const daysFromToday = (days: number) =>
	new Date(Date.parse(`${today}T00:00:00Z`) + days * 86_400_000)
		.toISOString()
		.slice(0, 10);

test("CURRENT_DATE mengisi tanggal hari ini (WIB)", () => {
	const values = initialValues(
		[{ fields: [field("enrolled_on", "date", "CURRENT_DATE")] }],
		null,
	);
	expect(values.enrolled_on).toBe(today);
});

test("CURRENT_DATE + 30 mengisi 30 hari setelah hari ini", () => {
	const values = initialValues(
		[{ fields: [field("due_on", "date", "CURRENT_DATE + 30")] }],
		null,
	);
	expect(values.due_on).toBe(daysFromToday(30));
});

test("nilai awal tidak menimpa baris yang sudah ada", () => {
	const values = initialValues(
		[{ fields: [field("due_on", "date", "CURRENT_DATE + 30")] }],
		{ due_on: "2027-01-05" },
	);
	expect(values.due_on).toBe("2027-01-05");
});
