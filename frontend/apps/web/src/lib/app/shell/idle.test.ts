import { expect, test } from "bun:test";
import { idleTooLong } from "./idle";

test("sesi berakhir tepat setelah batas waktu diam", () => {
	const start = 1_000_000;
	expect(idleTooLong(start, start + 14 * 60_000, 15)).toBe(false);
	expect(idleTooLong(start, start + 15 * 60_000, 15)).toBe(true);
});
