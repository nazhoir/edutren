import { describe, expect, test } from "bun:test";
import { MODULES } from "../../modules/index";
import { SCHEMA } from "../../shared/schema/schema";
import { SMART_SCREEN_SPECS } from "./screenSpecs";

// A column that does not exist is skipped without a word, on the screen and on paper.
describe("layar ringkasan hanya menunjuk kolom yang ada", () => {
	for (const [key, spec] of Object.entries(SMART_SCREEN_SPECS))
		test(key, () => {
			const view = MODULES.flatMap(({ views }) => views).find(
				({ custom }) => custom === key,
			);
			const table = SCHEMA[view?.table ?? ""];
			expect(table).toBeDefined();
			const columns = new Map(
				table?.columns.map((column) => [column.name, column]),
			);
			const added = SCHEMA[spec.joined ?? ""]?.columns ?? [];
			const known = [...columns.keys(), ...added.map(({ name }) => name)];
			const named = [
				spec.statusField,
				spec.dateField,
				spec.groupField,
				spec.amountField,
				...(spec.titleFields ?? []),
				...(spec.subtitleFields ?? []),
			].filter((name): name is string => Boolean(name));
			expect(named.filter((name) => !known.includes(name))).toEqual([]);
			const states = columns.get(spec.statusField ?? "")?.enum;
			if (states)
				expect(
					(spec.boardColumns ?? []).filter((state) => !states.includes(state)),
				).toEqual([]);
		});
});
