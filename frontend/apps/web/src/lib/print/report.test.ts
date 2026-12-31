import { expect, test } from "bun:test";
import { filterLine, isPending } from "./report";

test("keterangan saringan hanya menyebut yang dipakai", () => {
	expect(
		filterLine([
			{ label: "Semester", value: "2026/2027 Ganjil" },
			{ label: "Status", value: undefined },
			{ label: "Pencarian", value: "  " },
			{ label: "Kelas", value: " X-1 " },
		]),
	).toBe("Semester: 2026/2027 Ganjil · Kelas: X-1");
});

test("tabel menunggu selama masih ada nama yang dimuat", () => {
	const columns = [{ label: "Nama" }];
	expect(isPending(undefined)).toBe(false);
	expect(isPending({ columns, rows: [["Ahmad"], ["…"]] })).toBe(true);
	expect(isPending({ columns, rows: [["Ahmad"], ["–"]] })).toBe(false);
});
