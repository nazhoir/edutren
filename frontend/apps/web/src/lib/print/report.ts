// The shape of a printed report: what a screen shows, as plain text for `ReportDialog.svelte`.
export interface ReportColumn {
	label: string;
	/** Amounts and counts line up on the right. */
	right?: boolean;
}

export interface ReportTable {
	columns: ReportColumn[];
	rows: string[][];
	total?: string[];
}

/** What `cellText` gives for a name that is still being read. */
const PENDING = "…";

/** A sheet printed before its names arrive would keep the dots for good. */
export const isPending = (table: ReportTable | undefined): boolean =>
	table?.rows.some((row) => row.includes(PENDING)) ?? false;

/** The line under a report title that says which part of the data was printed. */
export function filterLine(
	filters: { label: string; value: string | undefined | null }[],
): string {
	return filters
		.filter(({ value }) => value?.trim())
		.map(({ label, value }) => `${label}: ${value?.trim()}`)
		.join(" · ");
}
