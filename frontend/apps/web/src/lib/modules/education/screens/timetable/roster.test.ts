import { expect, test } from "bun:test";
import { emptyGroups, groupName } from "./roster";

const boys = { assignment_id: "a", label: "Putra", teacher: "Budi" };
const girls = { assignment_id: "b", label: null, teacher: "Siti" };

test("kelompok tanpa label memakai nama gurunya", () => {
	expect([boys, girls].map(groupName)).toEqual(["Putra", "Siti"]);
});

test("kelompok kosong diperingatkan setelah kelompok lain terisi", () => {
	expect(emptyGroups([boys, girls], {})).toEqual([]);
	expect(emptyGroups([boys, girls], { s1: "a" })).toEqual([girls]);
	expect(emptyGroups([boys, girls], { s1: "a", s2: "b" })).toEqual([]);
	expect(emptyGroups([boys], {})).toEqual([]);
});
