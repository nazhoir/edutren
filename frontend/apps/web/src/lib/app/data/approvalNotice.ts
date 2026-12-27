// T-2xx: the "submitted for approval" message must name who the
// request goes to. The server sends `request.approver_roles` in the `202`
// reply (see `stage_change` in `generic_crud`); the role label map is in the UI dictionary.

import type { Row } from "../../shared/core/index";
import { enumLabel } from "../../shared/core/labels";

/** Approver roles from the `202` reply, without duplicates and without empty values. */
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

/** A status sentence naming the first-stage approver roles. */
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
