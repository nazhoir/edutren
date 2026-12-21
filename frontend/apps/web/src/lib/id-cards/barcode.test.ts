import { describe, expect, test } from "bun:test";
import { code128Path } from "./barcode";

describe("code128Path", () => {
	test("encodes ASCII text into bars with quiet zones", () => {
		const res = code128Path("ID-2026-001");
		expect(res.text).toBe("ID-2026-001");
		expect(res.width).toBeGreaterThan(100);
		expect(res.path.startsWith("M6 0h2v36h-2z")).toBe(true);
		expect(res.path.length).toBeGreaterThan(80);
	});

	test("strips non-ASCII characters and falls back cleanly", () => {
		const res = code128Path("éüñ");
		expect(res.text).toBe("EDUTREN");
		expect(res.width).toBeGreaterThan(60);
	});
});
