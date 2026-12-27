import { expect, test } from "bun:test";
import { changesOf, listed } from "../academic/classMembers";
import { rosterOf } from "./halaqah";

const roster = rosterOf({
	name: "Halaqah Utsman",
	students: [
		{
			student_id: "a",
			full_name: "Ahmad",
			nis: null,
			member: true,
			other_halaqah: null,
		},
		{
			student_id: "b",
			full_name: "Budi",
			nis: null,
			member: false,
			other_halaqah: "Halaqah Ali",
		},
	],
});

test("santri di halaqah lain tetap tampil dan ditambahkan, bukan dipindah", () => {
	expect(listed(roster, "open", "")).toHaveLength(2);
	expect(changesOf(roster, new Set(["a", "b"]))).toEqual({
		add: ["b"],
		transfer: [],
		remove: [],
	});
});

test("mencari nama halaqah lain menemukan anggotanya", () => {
	expect(listed(roster, "open", "ali").map((s) => s.student_id)).toEqual(["b"]);
});
