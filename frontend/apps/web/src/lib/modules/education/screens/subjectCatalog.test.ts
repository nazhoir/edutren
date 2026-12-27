import { describe, expect, test } from "bun:test";
import catalog from "../../../../../../../../backend/crates/modules/mod-academic/catalog/subjects.json";
import {
	adoptMessage,
	type CatalogItem,
	choices,
	groupByCluster,
	hoursText,
	matches,
} from "./subjectCatalog";

const items = catalog.map((entry) => ({
	...entry,
	subject_id: null,
})) as unknown as CatalogItem[];
const none = {
	framework: "",
	stage: "",
	phase: "",
	cluster: "",
	group: "",
	search: "",
};

describe("katalog mapel", () => {
	test("saringan dapat digabung", () => {
		const found = items.filter((i) =>
			matches(i, {
				...none,
				framework: "MERDEKA",
				stage: "SMA",
				phase: "F",
				search: "matematika",
			}),
		);
		expect(found.length).toBeGreaterThan(0);
		for (const item of found) {
			expect(item.framework).toBe("MERDEKA");
			expect(item.stage).toBe("SMA");
			expect(item.phases).toContain("F");
			expect(item.name.toLowerCase()).toContain("matematika");
		}
		expect(
			items.some((i) => matches(i, { ...none, framework: "K13", phase: "A" })),
		).toBe(false);
	});

	test("semua mapel masuk tepat satu rumpun", () => {
		const groups = groupByCluster(items);
		expect(groups.reduce((n, g) => n + g.items.length, 0)).toBe(items.length);
		expect(groups.map((g) => g.cluster)).toEqual(
			choices(items, (i) => i.cluster),
		);
	});

	test("jam pelajaran dan hasil penambahan", () => {
		expect(hoursText({ "7": 3, "8": 3 })).toBe("3 JP per minggu");
		expect(hoursText({ "10": 2, "11": 4.5 })).toBe(
			"2 sampai 4,5 JP per minggu",
		);
		expect(
			adoptMessage({
				created: 2,
				updated: 0,
				skipped: [{ key: "k", code: "MTK", name: "Matematika" }],
			}),
		).toBe(
			"2 mapel ditambahkan. Dilewati karena kodenya sudah dipakai mapel lain: Matematika (MTK).",
		);
	});
});
