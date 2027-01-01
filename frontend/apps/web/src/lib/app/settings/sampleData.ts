import type { DevSeedSummary } from "@edutren/api-client";
import { num } from "../../shared/core/format";

/** What one run of the sample data added, in one sentence or two. */
export function sampleDataNotice(summary: DevSeedSummary): string {
	const added = (
		[
			[summary.students, "peserta didik"],
			[summary.employees, "pegawai"],
			[summary.guardians, "hubungan orang tua"],
			[summary.classes, "kelas"],
			[summary.lessons, "jam pelajaran atau kelas kuliah"],
			[summary.invoices, "tagihan"],
			[summary.other_records, "data lain"],
		] as const
	)
		.filter(([count]) => count > 0)
		.map(([count, label]) => `${num(count)} ${label}`);
	const done =
		added.length > 0
			? `Data contoh ditambahkan: ${added.join(", ")}. ${summary.modules_enabled} modul aktif.`
			: "Data contoh sudah lengkap, tidak ada yang ditambahkan.";
	return summary.skipped.length > 0
		? `${done} Dilewati karena sudah ada data Anda di sana: ${summary.skipped.join(", ")}.`
		: done;
}
