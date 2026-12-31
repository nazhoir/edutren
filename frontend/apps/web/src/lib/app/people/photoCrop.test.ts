import { describe, expect, test } from "bun:test";
import { clampCrop, dragCrop, firstCrop, sourceSquare } from "./photoCrop";

const portrait = { width: 600, height: 1000 };

describe("potongan foto", () => {
	test("mulai dari persegi terbesar yang muat, sedikit di atas tengah", () => {
		const square = sourceSquare(firstCrop(portrait), portrait);
		expect(square.side).toBe(600);
		expect(square.x).toBe(0);
		expect(Math.round(square.y)).toBe(120);
	});

	test("tidak pernah keluar dari gambar", () => {
		for (const [dx, dy] of [
			[900, 900],
			[-900, -900],
			[0, 5000],
		] as const) {
			const square = sourceSquare(
				dragCrop({ zoom: 2, x: 0.5, y: 0.5 }, portrait, dx, dy, 288),
				portrait,
			);
			expect(square.x).toBeGreaterThanOrEqual(-0.001);
			expect(square.y).toBeGreaterThanOrEqual(-0.001);
			expect(square.x + square.side).toBeLessThanOrEqual(600.001);
			expect(square.y + square.side).toBeLessThanOrEqual(1000.001);
		}
	});

	test("gambar mengikuti arah geseran", () => {
		const start = { zoom: 2, x: 0.5, y: 0.5 };
		const moved = dragCrop(start, portrait, 40, 0, 288);
		expect(moved.x).toBeLessThan(start.x);
		expect(moved.y).toBe(start.y);
	});

	test("perbesaran dibatasi", () => {
		expect(clampCrop({ zoom: 0.2, x: 0.5, y: 0.5 }, portrait).zoom).toBe(1);
		expect(clampCrop({ zoom: 99, x: 0.5, y: 0.5 }, portrait).zoom).toBe(4);
	});
});
