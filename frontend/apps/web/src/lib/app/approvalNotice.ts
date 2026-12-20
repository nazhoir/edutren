// T-2xx: pesan "diajukan untuk persetujuan" harus menyebut kepada siapa
// permintaan itu ditujukan. Server mengirim `request.approver_roles` pada balasan
// `202` (lihat `stage_change` di `generic_crud`); peta label peran ada di kamus UI.

import type { Row } from "../shared/core/index";
import { enumLabel } from "../shared/core/labels";

/** Peran penyetuju dari balasan `202`, tanpa duplikat dan tanpa nilai kosong. */
export function approverRoles(
	request: Row | Record<string, unknown> | undefined | null,
): string[] {
	const raw = request?.approver_roles;
	if (!Array.isArray(raw)) return [];
	const roles = raw
		.map((role) => (typeof role === "string" ? role.trim() : ""))
		.filter(Boolean);
	return [...new Set(roles)];
}

/** Kalimat status yang menyebut peran penyetuju tahap pertama. */
export function pendingApprovalNotice(
	approverRolesValue: string[],
	fallback = "Diajukan untuk persetujuan.",
): string {
	if (approverRolesValue.length === 0) return fallback;
	const labels = approverRolesValue.map((role) => enumLabel(role));
	const target =
		labels.length === 1
			? labels[0]
			: labels.length === 2
				? `${labels[0]} dan ${labels[1]}`
				: `${labels.slice(0, -1).join(", ")}, dan ${labels.at(-1)}`;
	return `Diajukan untuk persetujuan kepada ${target}.`;
}
