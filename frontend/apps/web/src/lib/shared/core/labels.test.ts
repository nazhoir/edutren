import { expect, test } from "bun:test";
import "../schema/schema";
import { enumLabel, withColumnLabels } from "./labels";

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

test("satu kode dibaca sesuai kolomnya", () => {
	expect(enumLabel("TRANSFER")).toBe("Transfer");
	expect(enumLabel("TRANSFER", "zis_receipts.method")).toBe("Transfer");
	expect(enumLabel("TRANSFER", "hr_sk_documents.purpose")).toBe("Mutasi");
	expect(enumLabel("IN", "kop_savings.direction")).toBe("Setor");
	expect(enumLabel("OUT", "stu_transfers.kind")).toBe("Mutasi keluar");
	expect(enumLabel("OUT", "fo_visitors.status")).toBe("Sudah pulang");
	expect(enumLabel("DISPOSED", "mod_assets.status")).toBe("Dihapuskan");
	expect(enumLabel("DISPOSED", "ltr_incoming.status")).toBe("Didisposisi");
});
