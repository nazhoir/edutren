// Next steps of a transfer or a study plan, the same as the server allows.
import type { Row } from "../shared/core/types";

export const NEXT_STUDENT_STEPS: Record<string, readonly string[]> = {
	DRAFT: ["SUBMITTED", "APPROVED", "REJECTED", "CANCELLED"],
	SUBMITTED: ["APPROVED", "REJECTED", "CANCELLED"],
	APPROVED: ["RECEIVED", "DONE", "CANCELLED"],
	RECEIVED: ["DONE"],
};
export const NEXT_EMPLOYEE_STEPS: Record<string, readonly string[]> = {
	DRAFT: ["SUBMITTED", "APPROVED", "REJECTED"],
	SUBMITTED: ["APPROVED", "REJECTED"],
	APPROVED: ["DONE"],
};

export const NEXT_KRS_STEPS: Record<string, readonly string[]> = {
	DRAFT: ["SUBMITTED"],
	SUBMITTED: ["APPROVED", "REJECTED", "DRAFT"],
	APPROVED: ["DRAFT"],
	REJECTED: ["SUBMITTED"],
};

export const stepsFrom =
	(steps: Record<string, readonly string[]>) =>
	(row: Row): readonly string[] =>
		steps[String(row.status ?? "DRAFT")] ?? [];
