// A student's own study plans in their portal: what each status means to them and what they can do.
import type { Row } from "../../shared/core/index";

export const OWN_KRS = "/portal/higher_ed/krs";

/** `GET /api/v1/portal/higher_ed/krs/periods` */
export interface KrsOpening {
	/** Why no plan can be opened at all. */
	blocked: string | null;
	periods: { id: string; name: string; semester: number }[];
}

interface PlanState {
	note: string;
	/** Classes can still be changed. */
	open: boolean;
	/** The status the student may move the plan to. */
	next?: { status: "SUBMITTED" | "DRAFT"; label: string };
}

const SUBMIT = { status: "SUBMITTED", label: "Ajukan KRS" } as const;

/** What the student reads and may press for a plan. */
export function planState(row: Row): PlanState {
	switch (row.status) {
		case "SUBMITTED":
			return {
				note: "Menunggu keputusan dosen PA.",
				open: false,
				next: { status: "DRAFT", label: "Tarik kembali" },
			};
		case "APPROVED":
			return {
				note: "Disetujui. Perubahan kelas hanya lewat dosen PA.",
				open: false,
			};
		case "REJECTED":
			return {
				note: "Ditolak dosen PA. Ubah pilihan kelas, lalu ajukan lagi.",
				open: true,
				next: Number(row.total_sks) > 0 ? SUBMIT : undefined,
			};
		default:
			return Number(row.total_sks) > 0
				? {
						note: "Belum diajukan. Dosen PA melihatnya setelah Anda mengajukan.",
						open: true,
						next: SUBMIT,
					}
				: { note: "Belum ada kelas yang dipilih.", open: true };
	}
}
