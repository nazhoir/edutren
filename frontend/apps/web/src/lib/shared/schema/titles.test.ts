import { expect, test } from "bun:test";
import { MODULES } from "../../modules/index";
import type { Row } from "../core/types";
import { SCHEMA } from "./schema";
import { titleOf } from "./titles";

const ID = "01a2cc26-0000-7000-8000-000000000000";
/** One row per workspace: its screen says what it is. */
const SETTINGS = ["ai_settings", "dpd_settings", "wa_settings"];

test("setiap baris yang tampil di layar punya judul yang terbaca", () => {
	const shown = new Set(
		MODULES.flatMap((module) => module.views.map((view) => view.table)),
	);
	const unnamed: string[] = [];
	for (const table of shown) {
		const columns = SCHEMA[table]?.columns;
		if (!columns || SETTINGS.includes(table)) continue;
		const row: Record<string, unknown> = {};
		for (const { name, ref } of columns)
			row[name] = ref ?? (/minute|^day_of/.test(name) ? 1 : "teks");
		// A related row is only named when it is looked up in the table the column points to.
		const title = titleOf(table, { ...row, id: ID } as Row, (of, id) =>
			id === of ? "Nama" : null,
		);
		if (/01a2cc26|undefined|_/.test(title)) unnamed.push(`${table}: ${title}`);
	}
	expect(unnamed).toEqual([]);
});
