import { describe, expect, test } from "bun:test";
import { type HostBrand, textOn } from "../public";
import { touchIconUrl, webManifest } from "./web-manifest";

const brand: HostBrand = {
	display_name: "SMP Contoh Nusantara",
	primary_color: "#123456",
	logo_path: null,
	icon_path: "/public/brand-assets/abc",
	pwa: true,
};

describe("manifest per host", () => {
	test("the paid PWA uses the institution's name, color, and icon", () => {
		const manifest = webManifest(brand);
		expect(manifest.name).toBe("SMP Contoh Nusantara");
		expect(manifest.short_name).toBe("SMP Contoh");
		expect(manifest.theme_color).toBe("#123456");
		expect(manifest.icons[0].src).toBe("/api/v1/public/brand-assets/abc");
		expect(touchIconUrl(brand)).toBe("/api/v1/public/brand-assets/abc");
	});

	test("without the order the app stays Edutren", () => {
		for (const other of [null, { ...brand, pwa: false }]) {
			expect(webManifest(other).name).toBe("Edutren");
			expect(touchIconUrl(other)).toBe("/icons/apple-touch-icon.png");
		}
	});

	test("text on the brand color stays readable", () => {
		expect(textOn("#0B6B4E")).toBe("#FFFFFF");
		expect(textOn("#F2C14E")).toBe("#0F172A");
	});
});
