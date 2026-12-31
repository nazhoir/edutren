// What the placeholders of a letter stand for, in its body and in the texts above and below a page.
import { longDate } from "../../../print/profile";

export interface LetterView {
	letter_number?: string | null;
	title: string;
	recipient?: string | null;
	recipient_role?: string | null;
	recipient_address?: string | null;
	letter_date?: string | null;
	body: string;
	attachment?: string | null;
	classification_code?: string | null;
}

export function letterFields(
	letter: Omit<LetterView, "body">,
	institution: string,
	signer = "",
): Record<string, string> {
	const date = longDate(letter.letter_date ?? new Date());
	return {
		nama_penerima: letter.recipient ?? "",
		jabatan_penerima: letter.recipient_role ?? "",
		alamat_penerima: letter.recipient_address ?? "",
		tanggal_surat: date,
		nomor_surat: letter.letter_number ?? "",
		perihal: letter.title ?? "",
		lampiran: letter.attachment || "-",
		kode_surat: letter.classification_code ?? "",
		nama_organisasi: institution,
		nama_penandatangan: signer === "(nama penandatangan)" ? "" : signer,
		// Legacy aliases
		tujuan: letter.recipient ?? "",
		tanggal: date,
		lembaga: institution,
		nama: letter.recipient ?? "",
	};
}
