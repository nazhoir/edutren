// Pemberitahuan lisensi untuk admin (`GET /license-status`). Murni agar dapat diuji
// `bun test` tanpa merender komponen. Teks tidak memuat token, kunci, atau rincian
// teknis verifikasi; hanya apa yang perlu dilakukan admin.

import type { LicenseStatus } from "@edutren/api-client";
import { dateTimeId } from "../shared/core/format";

export type LicenseNoticeTone = "danger" | "warning" | "info";

export interface LicenseNotice {
	tone: LicenseNoticeTone;
	title: string;
	body: string;
}

function formatDate(raw: string | null): string | null {
	if (!raw) return null;
	const text = dateTimeId(raw);
	return text === "—" ? null : `${text} WIB`;
}

/** Pemberitahuan berurutan dari yang paling mendesak; kosong bila semua baik. */
export function licenseNotices(
	status: LicenseStatus | null | undefined,
): LicenseNotice[] {
	if (!status) return [];
	const notices: LicenseNotice[] = [];
	for (const item of status.licenses) {
		const owner = item.org_name ? ` untuk ${item.org_name}` : "";
		if (item.status === "REVOKED") {
			notices.push({
				tone: "danger",
				title: "Lisensi dicabut",
				body: `Lisensi${owner} sudah dicabut. Buat token baru di dashboard Edutren, lalu hubungi pengelola server.`,
			});
		} else if (item.status === "EXPIRED") {
			notices.push({
				tone: "danger",
				title: "Lisensi kedaluwarsa",
				body: `Lisensi${owner} sudah habis masa berlakunya. Perpanjang di dashboard Edutren.`,
			});
		} else if (item.locked) {
			notices.push({
				tone: "danger",
				title: "Aplikasi terkunci",
				body: "Server ini belum berhasil melapor ke Edutren sejak batas waktunya. Periksa koneksi internet server; kunci terbuka setelah laporan berikutnya berhasil.",
			});
		} else if (item.report_overdue || item.last_report_failed) {
			const deadline = formatDate(item.lock_after);
			notices.push({
				tone: "warning",
				title: "Laporan lisensi tertunda",
				body: deadline
					? `Server ini belum berhasil melapor ke Edutren. Pastikan server tersambung ke internet sebelum ${deadline}, agar aplikasi tidak terkunci.`
					: "Server ini belum berhasil melapor ke Edutren. Pastikan server tersambung ke internet.",
			});
		}
		if (item.update_outdated && item.latest_version) {
			notices.push({
				tone: item.update_required ? "warning" : "info",
				title: item.update_required
					? "Pembaruan keamanan tersedia"
					: "Versi baru tersedia",
				body: item.update_required
					? `Edutren ${item.latest_version} memuat perbaikan keamanan. Minta pengelola server memperbarui aplikasi.`
					: `Edutren ${item.latest_version} sudah tersedia. Pengelola server dapat memperbarui kapan saja.`,
			});
		}
		if (item.warning_code === "managed_quota_exceeded") {
			const detail =
				item.warning_total != null && item.warning_quota != null
					? ` (${item.warning_total} dari kuota ${item.warning_quota})`
					: "";
			notices.push({
				tone: "warning",
				title: "Pengguna melebihi kuota",
				body: `Jumlah pengguna${detail} melebihi kuota paket managed. Tambah kuota di dashboard Edutren.`,
			});
		}
		if (item.development) {
			notices.push({
				tone: "info",
				title: "Mode pengembangan",
				body: "Instalasi ini memakai lisensi pengembangan. Gunakan hanya untuk uji coba, bukan data sungguhan.",
			});
		}
	}
	return notices;
}
