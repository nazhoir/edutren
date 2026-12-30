import { expect, test } from "bun:test";
import { SCHEMA } from "./schema";
import { REVISION_COLUMNS } from "./schema.targets";

// Regression: a column without a CHECK in the database lost its declared choices, so forms asked
// for a raw code such as SUMATIF_LM in a text box.
test("pilihan yang dideklarasikan tidak hilang pada kolom nyata", () => {
	const lost = Object.entries(REVISION_COLUMNS).flatMap(([table, columns]) =>
		columns
			.filter(
				({ name, enum: choices }) =>
					choices &&
					!SCHEMA[table]?.columns.find((one) => one.name === name)?.enum,
			)
			.map(({ name }) => `${table}.${name}`),
	);
	expect(lost).toEqual([]);
	expect(
		SCHEMA.grd_components.columns.find(({ name }) => name === "kind")?.kind,
	).toBe("enum");
});
