import { describe, expect, test } from "bun:test";
import { terbilang } from "./terbilang";

describe("terbilang", () => {
	test.each([
		[0, "Nol rupiah"],
		[100, "Satu rupiah"],
		[1_000, "Sepuluh rupiah"],
		[1_100, "Sebelas rupiah"],
		[1_900, "Sembilan belas rupiah"],
		[2_100, "Dua puluh satu rupiah"],
		[10_000, "Seratus rupiah"],
		[11_100, "Seratus sebelas rupiah"],
		[100_000, "Seribu rupiah"],
		[150_000, "Seribu lima ratus rupiah"],
		[1_100_000, "Sebelas ribu rupiah"],
		[10_000_000, "Seratus ribu rupiah"],
		[100_100_000, "Satu juta seribu rupiah"],
		[150_000_000, "Satu juta lima ratus ribu rupiah"],
		[
			123_456_789_000,
			"Satu miliar dua ratus tiga puluh empat juta lima ratus enam puluh tujuh ribu delapan ratus sembilan puluh rupiah",
		],
		[250_050, "Dua ribu lima ratus rupiah lima puluh sen"],
	])("%d", (minor, words) => {
		expect(terbilang(minor)).toBe(words);
	});
});
