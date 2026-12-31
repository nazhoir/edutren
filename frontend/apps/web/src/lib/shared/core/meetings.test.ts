import { expect, test } from "bun:test";
import { filledMeetings, meetingsProblem, meetingText } from "./meetings";

const friday = { day_of_week: 5, starts_minute: 480, ends_minute: 580 };
const blank = { day_of_week: null, starts_minute: null, ends_minute: null };

test("baris pertemuan yang dibiarkan kosong tidak ikut disimpan", () => {
	expect(filledMeetings([blank, { ...friday, room: " 101 " }])).toEqual([
		{ ...friday, room: "101" },
	]);
	expect(filledMeetings("")).toEqual([]);
	expect(meetingsProblem([blank, friday])).toBeNull();
});

test("pertemuan yang belum lengkap disebut nomornya", () => {
	expect(meetingsProblem([friday, { ...friday, ends_minute: null }])).toBe(
		"Pertemuan ke-3: isi hari, jam mulai, dan jam selesai, atau hapus barisnya.",
	);
	expect(meetingsProblem([{ ...friday, ends_minute: 470 }])).toBe(
		"Pertemuan ke-2: jam selesai harus setelah jam mulai.",
	);
	expect(meetingsProblem([{ ...blank, room: "Lab" }])).toStartWith(
		"Pertemuan ke-2: isi hari",
	);
});

test("tulisan satu pertemuan", () => {
	expect(meetingText(friday)).toBe("Jumat 08.00–09.40");
	expect(meetingText({ ...friday, room: "Lab" })).toBe("Jumat 08.00–09.40, Lab");
});
