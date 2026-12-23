import { expect, test } from "bun:test";
import { withColumnLabels } from "./labels";

test("pesan server memakai nama isian, bukan nama kolom", () => {
	expect(withColumnLabels("published_year harus 1400-2200.")).toBe(
		"Tahun terbit harus 1400-2200.",
	);
	expect(withColumnLabels("ends_on harus setelah starts_on.")).toBe(
		"Tanggal selesai harus setelah tanggal mulai.",
	);
	expect(withColumnLabels("Kode uji_coba_x tidak dikenal.")).toBe(
		"Kode uji_coba_x tidak dikenal.",
	);
});
