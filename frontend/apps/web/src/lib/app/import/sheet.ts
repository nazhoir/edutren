// Reads a filled template: finds the header row, checks every row, and builds the requests.

import { randomUuid } from "@edutren/api-client";
import { num } from "../../shared/core/format";
import type { ViewConfig } from "../../modules/index";
import { writeEndpointForTable } from "../adapter";
import { type ImportColumn, importColumns, importSpec } from "./columns";
import {
	normalizeText,
	type ReferenceList,
	referenceMatcher,
} from "./references";
import type { ImportSpec } from "./specs";
import { type CellContext, cellText, convertCell } from "./values";
import {
	type ReadCell,
	type ReadSheet,
	type ReadWorkbook,
	SpreadsheetError,
} from "./xlsx";

/** Rows accepted per file; larger data is split over several files. */
export const MAX_ROWS = 5000;
export const DATA_SHEET = "Data";
export const NOTE_HEADER = "Keterangan impor";

export interface ImportPlan {
	view: ViewConfig;
	spec: ImportSpec;
	columns: ImportColumn[];
	/** Where one row is created (unless the table has its own request shape). */
	endpoint: string;
}

export interface RowIssue {
	/** Column label; empty when the problem concerns the whole row. */
	column: string;
	message: string;
}

export interface ImportRow {
	/** The row number shown by Excel. */
	line: number;
	cells: (ReadCell | undefined)[];
	path: string;
	body: Record<string, unknown>;
	issues: RowIssue[];
	/** Sent with the row so repeating a failed upload cannot store it twice. */
	key: string;
}

export interface ParsedSheet {
	rows: ImportRow[];
	/** Column titles in the file that match no column and are skipped. */
	ignored: string[];
}

export function importPlan(
	view: ViewConfig | undefined,
	category?: string | null,
): ImportPlan | null {
	const spec = importSpec(view);
	if (!view || !spec) return null;
	const endpoint = writeEndpointForTable(view.table, view.module, "post");
	if (!endpoint && !spec.request) return null;
	return {
		view,
		spec,
		columns: importColumns(view, category),
		endpoint: endpoint ?? "",
	};
}

function headerKey(text: string): string {
	return normalizeText(text.replace(/\*|\(wajib\)/gi, ""))
		.replace(/[\s_/.-]+/g, " ")
		.trim();
}

function matchHeaders(
	cells: (ReadCell | undefined)[],
	columns: ImportColumn[],
): Map<string, number> {
	const found = new Map<string, number>();
	const keys = new Map<string, string>();
	for (const column of columns) keys.set(headerKey(column.name), column.name);
	for (const column of columns) keys.set(headerKey(column.label), column.name);
	cells?.forEach((cell, index) => {
		const name = keys.get(headerKey(cellText(cell)));
		if (name && !found.has(name)) found.set(name, index);
	});
	return found;
}

/** The best header row within the first rows of any sheet, preferring the "Data" sheet. */
function findHeader(sheets: ReadSheet[], columns: ImportColumn[]) {
	let best: { sheet: ReadSheet; row: number; map: Map<string, number> } | null =
		null;
	const ordered = [...sheets].sort(
		(a, b) =>
			Number(normalizeText(b.name) === "data") -
			Number(normalizeText(a.name) === "data"),
	);
	for (const sheet of ordered) {
		for (let row = 0; row < Math.min(sheet.rows.length, 10); row++) {
			const map = matchHeaders(sheet.rows[row] ?? [], columns);
			if (map.size > (best?.map.size ?? 0)) best = { sheet, row, map };
		}
		if (best?.sheet === sheet) return best;
	}
	return best;
}

export function parseSheet(
	plan: ImportPlan,
	workbook: ReadWorkbook,
	references: ReferenceList[],
	newKey: () => string = randomUuid,
): ParsedSheet {
	const header = findHeader(workbook.sheets, plan.columns);
	const missing = plan.columns.filter(
		(column) => column.required && !header?.map.has(column.name),
	);
	if (!header || missing.length) {
		throw new SpreadsheetError(
			header
				? `Kolom wajib tidak ditemukan: ${missing.map((c) => c.label).join(", ")}. Gunakan templat dari halaman ini dan jangan mengubah baris judul.`
				: "Baris judul tidak dikenali. Gunakan templat yang diunduh dari halaman ini.",
		);
	}
	const { sheet, row: headerRow, map } = header;
	const used = new Set(map.values());
	const ignored = (sheet.rows[headerRow] ?? [])
		.map((cell, index) => (used.has(index) ? "" : cellText(cell)))
		.filter((title) => title && title !== NOTE_HEADER);

	const matchers = new Map(
		references.map((list) => [list.table, referenceMatcher(list.options)]),
	);
	const context: CellContext = {
		reference: (table, text) =>
			matchers.get(table)?.(text) ?? { problem: "unknown" },
	};
	const seen = new Map<string, number>();
	const rows: ImportRow[] = [];
	for (let index = headerRow + 1; index < sheet.rows.length; index++) {
		const source = sheet.rows[index];
		const cells = plan.columns.map((column) => {
			const at = map.get(column.name);
			const cell = at === undefined ? undefined : source?.[at];
			if (!cell || !cellText(cell)) return undefined;
			// Workbooks from old Excel for Mac count days from 1904.
			return workbook.date1904 && cell.date && typeof cell.value === "number"
				? { ...cell, value: cell.value + 1462 }
				: cell;
		});
		if (!cells.some(Boolean)) continue;
		if (rows.length >= MAX_ROWS) {
			throw new SpreadsheetError(
				`Satu berkas maksimal ${num(MAX_ROWS)} baris. Bagi datanya ke beberapa berkas.`,
			);
		}
		rows.push(checkRow(plan, index + 1, cells, context, seen, newKey()));
	}
	if (!rows.length) {
		throw new SpreadsheetError(
			`Lembar ${DATA_SHEET} belum berisi data. Isi mulai baris di bawah judul.`,
		);
	}
	return { rows, ignored };
}

function checkRow(
	plan: ImportPlan,
	line: number,
	cells: (ReadCell | undefined)[],
	context: CellContext,
	seen: Map<string, number>,
	key: string,
): ImportRow {
	const issues: RowIssue[] = [];
	const values: Record<string, unknown> = {};
	plan.columns.forEach((column, i) => {
		const cell = cells[i];
		if (!cell) {
			if (column.required)
				issues.push({ column: column.label, message: "Wajib diisi." });
			else if (column.fallback !== undefined)
				values[column.name] = column.fallback;
			return;
		}
		const result = convertCell(column, cell, context);
		if ("error" in result) {
			issues.push({ column: column.label, message: result.error });
			return;
		}
		values[column.name] = result.value;
		if (!plan.spec.unique?.includes(column.name)) return;
		const mark = `${column.name}\n${normalizeText(String(result.value))}`;
		const first = seen.get(mark);
		if (first) {
			issues.push({
				column: column.label,
				message: `Sama dengan baris ${first} di berkas ini.`,
			});
		} else seen.set(mark, line);
	});
	let path = plan.endpoint;
	let body = values;
	if (plan.spec.request && !issues.length) {
		const request = plan.spec.request(values);
		if ("errors" in request) {
			for (const [name, message] of Object.entries(request.errors)) {
				issues.push({ column: labelOf(plan, name), message });
			}
		} else ({ path, body } = request);
	}
	return { line, cells, path, body, issues, key };
}

/** Column label of an API field, for problems reported by the server. */
export function labelOf(plan: ImportPlan, field: string): string {
	return plan.columns.find((column) => column.name === field)?.label ?? "";
}
