import { describe, expect, test } from "bun:test";
import {
	barcodeValue,
	type CardElement,
	cardPlace,
	cardSize,
	defaultFront,
	designOf,
	fieldValue,
	fitSide,
	isStarter,
	limitNumber,
	missingParts,
	normalizeSide,
	outsideCard,
	parseUids,
	qrPath,
	sameSize,
	sheetGrid,
	starterSide,
} from "./design";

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

	test("the starter design fits every card size, upright and lying", () => {
		for (const area of [
			cardSize("CR80", "landscape"),
			cardSize("CR80", "portrait"),
			cardSize("A7", "portrait"),
			cardSize("A7", "landscape"),
			cardSize("CUSTOM", "landscape", 200, 40),
			cardSize("CUSTOM", "portrait", 40, 60),
		]) {
			for (const which of ["front", "back"] as const) {
				const side = starterSide(which, area);
				expect(outsideCard(side, area)).toEqual([]);
				expect(isStarter(which, side, area)).toBe(true);
				const qr = side.elements.find((e) => e.type === "qr");
				expect(qr?.w).toBe(qr?.h as number);
			}
		}
		expect(starterSide("front", cardSize("CR80"))).toEqual(defaultFront());
	});

	test("a changed design keeps its place and can be fitted to a smaller card", () => {
		const wide = cardSize("CR80", "landscape");
		const upright = cardSize("CR80", "portrait");
		const side = starterSide("front", wide);
		const moved = { ...side, elements: side.elements.map((e, i) => (i ? e : { ...e, h: 20 })) };
		expect(isStarter("front", moved, wide)).toBe(false);
		expect(outsideCard(moved, upright).length).toBeGreaterThan(0);
		expect(outsideCard(fitSide(moved, upright), upright)).toEqual([]);
	});

	test("numbers stay between the limits the server draws", () => {
		expect(limitNumber("opacity", 3, 1)).toBe(1);
		expect(limitNumber("size_pt", 1, 8)).toBe(4);
		expect(limitNumber("x", Number.NaN, 5)).toBe(5);
	});

	test("a card is drawn with its own design, else with the main one", () => {
		const stored = (id: string, size_code: string, is_default = false) => ({
			id, size_code, is_default, front_json: null, back_json: null,
		});
		const all = [stored("a", "CR80"), stored("b", "A7", true)];
		expect(designOf(all, "a").size.width).toBe(85.6);
		expect(designOf(all, null).size.width).toBe(105);
		expect(designOf([], "x").size.width).toBe(85.6);
	});

	test("pasted UIDs skip the heading and name the lines that miss a value", () => {
		expect(parseUids("NIS;UID\n2026001;04A1\n\n2026002\n2026003\t04B2")).toEqual({
			items: [
				{ number: "2026001", card_uid: "04A1" },
				{ number: "2026003", card_uid: "04B2" },
			],
			incomplete: [4],
		});
	});
});

describe("card print", () => {
	const card = { width: 85.6, height: 54 };
	const a4 = { width: 194, height: 281, gap: 4 };

	test("a sheet the size of the card holds exactly one card at the corner", () => {
		for (const size of [card, { width: 54, height: 85.6 }, { width: 74, height: 105 }]) {
			const sheet = { ...size, gap: 0 };
			expect(sheetGrid(size, sheet)).toEqual({ cols: 1, rows: 1, fits: true });
			expect(cardPlace(0, size, size, sheet, false)).toEqual({ left: 0, top: 0 });
			expect(cardPlace(0, size, size, sheet, true).left).toBeCloseTo(0);
		}
		expect(sheetGrid({ width: 74, height: 105 }, { ...card, gap: 0 }).fits).toBe(false);
	});

	test("the back lies behind its own front, also for a smaller card in the batch", () => {
		const small = { width: 60, height: 40 };
		expect(sheetGrid(card, a4)).toEqual({ cols: 2, rows: 4, fits: true });
		for (const [index, one] of [card, small, small, card].entries()) {
			const front = cardPlace(index, one, card, a4, false);
			const back = cardPlace(index, one, card, a4, true);
			expect(back.top).toBe(front.top);
			expect(back.left + one.width).toBeCloseTo(a4.width - front.left);
		}
		expect(sameSize(card, small)).toBe(false);
	});

	test("a card says what stays empty and carries no made-up barcode", () => {
		const design = designOf([], null);
		const holder = { holder_name: "Ani", number: null, card_uid: null, photo_url: null };
		expect(missingParts(design, holder, null)).toEqual(["logo", "foto", "nomor induk", "isi barcode"]);
		expect(missingParts(design, { ...holder, number: "12", photo_url: "x" }, "logo")).toEqual([]);
		const bars = { id: "b", type: "barcode", x: 0, y: 0, w: 9, h: 9, barcode_field: "number" } as CardElement;
		expect(barcodeValue(bars, holder)).toBe("");
		expect(barcodeValue(bars, { ...holder, card_uid: "AA01" })).toBe("AA01");
	});

	test("designer, preview, and paper draw the elements with the same markup", async () => {
		const source = await Bun.file(new URL("./CardFace.svelte", import.meta.url)).text();
		expect(source.split("{@render content(el)}")).toHaveLength(2);
		expect(source.slice(source.indexOf('class="hit"')).split("</button>")[0]).not.toContain("content");
	});
});
