// The marks each sheet offers, in the order the buttons stand.
import { enumLabel } from "../../../../shared/core/labels";
import type { Choice } from "./marks";

const choice = (value: string, short?: string): Choice => ({
	value,
	label: enumLabel(value),
	short,
});

/** Schools write these codes on the report itself, so the buttons may too. */
export const LEVELS = ["BB", "MB", "BSH", "SB"].map((code) =>
	choice(code, code),
);
export const PREDICATES = ["SANGAT_BAIK", "BAIK", "CUKUP", "KURANG"].map(
	(value) => choice(value),
);
export const ATTENDANCE = ["PRESENT", "LATE", "PERMIT", "SICK", "ABSENT"].map(
	(value) => choice(value),
);
