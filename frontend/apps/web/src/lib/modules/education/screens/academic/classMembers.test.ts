import { expect, test } from "bun:test";
import {
	type ClassRoster,
	type ClassStudent,
	changesOf,
	changeText,
	listed,
	membersFirst,
} from "./classMembers";

const student = (
	student_id: string,
	extra: Partial<ClassStudent> = {},
): ClassStudent => ({
	student_id,
	full_name: `Siswa ${student_id}`,
	nis: null,
	member: false,
	other_class: null,
	last_class: null,
	...extra,
});

const homeroom: ClassRoster = {
	class_name: "XI-A",
	quota: 32,
	homeroom: true,
	students: [
		student("a"),
		student("b", { member: true }),
		student("c", { other_class: "XI-B" }),
		student("d", { last_class: "X-A" }),
	],
};
const ids = (students: ClassStudent[]) => students.map((s) => s.student_id);

test("siswa di rombel lain disembunyikan sampai diminta", () => {
	expect(ids(listed(homeroom, "open", ""))).toEqual(["a", "b", "d"]);
	expect(ids(listed(homeroom, "members", ""))).toEqual(["b"]);
	expect(ids(listed(homeroom, "all", ""))).toEqual(["a", "b", "c", "d"]);
});

test("pencarian juga menemukan rombel semester lalu", () => {
	expect(ids(listed(homeroom, "open", "x-a"))).toEqual(["d"]);
	expect(ids(listed(homeroom, "all", "xi-b"))).toEqual(["c"]);
});

test("hanya selisih yang dikirim, dan pindah dipisah dari masuk", () => {
	const changes = changesOf(homeroom, new Set(["a", "c", "d"]));
	expect(changes).toEqual({ add: ["a", "d"], transfer: ["c"], remove: ["b"] });
	expect(changeText(changes)).toBe("2 masuk, 1 pindah, 1 keluar");
	expect(changeText(changesOf(homeroom, new Set(["b"])))).toBe("");
});

test("kelas peminatan tidak memindahkan siswa dari rombel induknya", () => {
	const elective = { ...homeroom, homeroom: false };
	expect(ids(listed(elective, "open", ""))).toEqual(["a", "b", "c", "d"]);
	expect(changesOf(elective, new Set(["b", "c"]))).toEqual({
		add: ["c"],
		transfer: [],
		remove: [],
	});
});

test("anggota tampil lebih dulu", () => {
	expect(ids(membersFirst(homeroom.students))).toEqual(["b", "a", "c", "d"]);
});
