import { expect, test } from "bun:test";
import { ACTION_GUIDES } from "./actionGuides";
import { ACTIONS } from "./actions";

const actions = Object.values(ACTIONS).flat();

test("setiap tindakan menjelaskan akibatnya", () => {
	const silent = actions
		.filter(
			(action) =>
				!action.dialog &&
				!action.confirm &&
				!action.steps?.length &&
				!ACTION_GUIDES[`${action.table}.${action.key}`],
		)
		.map((action) => `${action.table}.${action.key}`);
	expect(silent).toEqual([]);
});

test("setiap penjelasan punya tindakannya", () => {
	const known = new Set(actions.map(({ table, key }) => `${table}.${key}`));
	expect(Object.keys(ACTION_GUIDES).filter((key) => !known.has(key))).toEqual(
		[],
	);
});
