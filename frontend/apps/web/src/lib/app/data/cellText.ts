// The text a value is shown as: names for ids, labels for codes, Indonesian dates and money.
// Search and CSV use it, so they work on what the user sees and not on what is stored.
import {
	autoDateId,
	dateId,
	enumLabel,
	minutesToClock,
	rupiah,
} from "../../shared/core/format";
import type { Row } from "../../shared/core/index";
import { DAY_NAMES } from "../../shared/core/labels";
import { asMeetings, meetingText } from "../../shared/core/meetings";
import { refIn, type TypedField } from "./form";
import { relationLabel, relationPending } from "./relationLabels.svelte";
import { objectText } from "./structured";

/** Text of `row[name]`; `field` is missing for a value the schema does not know. */
export function cellText(
	name: string,
	value: unknown,
	field: TypedField | undefined,
	row: Row,
): string {
	if (value === null || value === undefined || value === "") return "–";
	const relation = field && refIn(field, row);
	// Some lists send the name next to the id, for roles that may not read the related table.
	const sent = relation && row[name.replace(/_(id|by)$/, "_name")];
	if (typeof sent === "string" && sent) return sent;
	if (relation)
		return (
			relationLabel(relation, value) ??
			(relationPending(relation, value) ? "…" : `${String(value).slice(0, 8)}…`)
		);
	const option = field?.options.find((item) => item.value === String(value));
	if (option) return option.label;
	if (typeof value === "boolean") return value ? "Ya" : "Tidak";
	if (field?.column.kind === "enum") return enumLabel(value);
	if (name.endsWith("_minor")) return rupiah(value);
	if (name.endsWith("_minute")) return minutesToClock(value);
	if (name === "day_of_week")
		return DAY_NAMES[Number(value) % 7] ?? String(value);
	if (
		typeof value === "string" &&
		/^\d{4}-\d{2}-\d{2}(?:[T ]\d{2}:\d{2})?/.test(value)
	)
		return autoDateId(value);
	if (field?.kind === "meetings")
		return asMeetings(value).map(meetingText).join("; ") || "–";
	if (typeof value === "object") return objectText(value, field?.parts);
	return String(value);
}

/** Does the row hold `needle` (lower case) in a value it stores or in the text shown for it? */
export function rowMatches(
	row: Row,
	needle: string,
	fields: Iterable<TypedField>,
	skip: ReadonlySet<string>,
): boolean {
	const has = (text: unknown) => String(text).toLowerCase().includes(needle);
	for (const field of fields) {
		const value = row[field.name];
		if (value == null) continue;
		if (has(cellText(field.name, value, field, row))) return true;
		// Cells shorten the month ("Des"), other places write it out.
		if (/^date/.test(field.column.kind) && has(dateId(value))) return true;
	}
	return Object.entries(row).some(
		([name, value]) =>
			!skip.has(name) &&
			value != null &&
			// An id is never what someone types.
			!/_id$/.test(name) &&
			typeof value !== "object" &&
			has(value),
	);
}
