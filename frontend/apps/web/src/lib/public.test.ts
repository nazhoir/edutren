import { describe, expect, test } from "bun:test";
import { blockImages } from "./public";

const block = (block_type: string, text: string) =>
	blockImages({ block_type, content: { text }, position: 1 });

describe("blok halaman publik", () => {
	test("alamat gambar menjadi gambar, sisanya keterangan", () => {
		expect(block("image", "https://a.id/x.jpg\nGedung baru")).toEqual({
			images: ["https://a.id/x.jpg"],
			text: "Gedung baru",
		});
		expect(
			block("gallery", "https://a.id/1.jpg\nhttps://a.id/2.jpg").images,
		).toHaveLength(2);
	});
	test("hanya https, dan teks biasa tidak diubah", () => {
		expect(block("image", "javascript:alert(1)").images).toEqual([]);
		expect(block("text", "Lihat\nhttps://a.id/x.jpg")).toEqual({
			images: [],
			text: "Lihat\nhttps://a.id/x.jpg",
		});
	});
});
