import { expect, test } from "bun:test";
import { changeFor, likelyCash } from "./cash";

const rp = (amount: number) => amount * 100;

test("kembalian adalah uang diterima dikurangi total", () => {
	expect(changeFor(rp(13_000), rp(20_000))).toBe(rp(7_000));
	expect(changeFor(rp(13_000), rp(10_000))).toBe(rp(-3_000));
	expect(changeFor(rp(13_000), null)).toBeNull();
});

test("saran uang tunai selalu lebih besar dari total dan tidak berulang", () => {
	expect(likelyCash(rp(13_000))).toEqual([rp(15_000), rp(20_000), rp(50_000)]);
	expect(likelyCash(rp(20_000))).toEqual([rp(50_000), rp(100_000)]);
	expect(likelyCash(rp(120_500))).toEqual([rp(125_000), rp(130_000), rp(140_000)]);
	expect(likelyCash(0)).toEqual([]);
});
