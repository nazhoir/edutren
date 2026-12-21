// Shared error & write result types for the real UI adapters (no seed/demo).
import type { Row } from "./types";

export class ApiError extends Error {
	status: number;
	code: string;
	ruleRef?: string;
	fieldErrors?: Record<string, string>;

	constructor(
		status: number,
		code: string,
		message: string,
		extra: { ruleRef?: string; fieldErrors?: Record<string, string> } = {},
	) {
		super(message);
		this.status = status;
		this.code = code;
		this.ruleRef = extra.ruleRef;
		this.fieldErrors = extra.fieldErrors;
	}
}

export interface ListResult {
	items: Row[];
	total: number;
	/** Count per status value (for status tabs). */
	counts: Record<string, number>;
	/** Next page cursor (`meta.next_cursor`); `null` when there are no more pages. */
	nextCursor?: string | null;
	/** There are more rows after this page (`meta.has_more`). */
	hasMore?: boolean;
}

/** A write result held by the approval engine, not yet touching the data. */
export interface PendingChange {
	pending: true;
	request: Row;
	message: string;
}

export type WriteResult = Row | PendingChange;

export function isPending(value: Row | PendingChange): value is PendingChange {
	return (value as PendingChange).pending === true;
}

export interface NavLink {
	label: string;
	href: string;
	icon?: string;
	badge?: number;
	children?: NavLink[];
	exact?: boolean;
}

export interface NavSection {
	title?: string;
	links: NavLink[];
}
