// Tipe galat & hasil tulis bersama untuk adapter UI nyata (tanpa seed/demo).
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
	/** Jumlah per nilai status (untuk tab status). */
	counts: Record<string, number>;
	/** Cursor halaman berikutnya (`meta.next_cursor`); `null` bila tidak ada halaman lagi. */
	nextCursor?: string | null;
	/** Ada baris lagi setelah halaman ini (`meta.has_more`). */
	hasMore?: boolean;
}

/** Hasil tulis yang ditahan mesin persetujuan, belum menyentuh data. */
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
