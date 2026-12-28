import { describe, expect, test } from "bun:test";
import { cardSize, defaultFront, fieldValue, normalizeSide, qrPath } from "./design";

describe("card design", () => {
	test("broken stored sides fall back and bad values are dropped", () => {
		const fallback = defaultFront();
		expect(normalizeSide(null, fallback)).toBe(fallback);
		const side = normalizeSide(
			{ background: "red", elements: [{ type: "script" }, { type: "text", x: 500, color: "url(x)", text: "Hai" }] },
			fallback,
		);
		expect(side.background).toBe("#ffffff");
		expect(side.elements).toHaveLength(1);
		expect(side.elements[0]?.x).toBe(300);
		expect(side.elements[0]?.color).toBeUndefined();
	});

	test("portrait swaps the card size", () => {
		expect(cardSize("CR80", "portrait")).toEqual({ width: 54, height: 85.6 });
		expect(cardSize("unknown")).toEqual({ width: 85.6, height: 54 });
	});

	test("fields show sample data in the designer and real data when printing", () => {
		expect(fieldValue("holder_name", null, "")).toBe("Ahmad Fauzan");
		expect(fieldValue("role", { holder_name: "A", role: "EMPLOYEE" }, "")).toBe("Pegawai");
		expect(fieldValue("valid_until", { holder_name: "A" }, "")).toBe("Berlaku selama aktif");
	});

	test("QR is a square path", () => {
		const qr = qrPath("POSTCARD:ABC:token");
		expect(qr.size).toBeGreaterThanOrEqual(21);
		expect(qr.path.startsWith("M")).toBe(true);
	});
});
