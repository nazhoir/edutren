// A small .xlsx writer and reader for the import templates: text and number cells, a fixed
// set of styles, drop-down lists, and frozen headers. Only the ZIP layer is a dependency.
//
// Codes such as a NIK (16 digits) or an NISN with a leading zero must live in cells formatted as
// text: Excel keeps 15 digits of a number and drops leading zeros.

import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";

export type CellStyle =
	| "normal"
	| "title"
	| "heading"
	| "header"
	| "headerRequired"
	| "text"
	| "money"
	| "wrap"
	| "note";

export interface StyledCell {
	value: string | number | null;
	style?: CellStyle;
}
export type Cell = StyledCell | string | number | null;

export interface ListValidation {
	/** 0-based column and rows (inclusive) the list applies to. */
	column: number;
	firstRow: number;
	lastRow: number;
	/** The range holding the choices, e.g. `Referensi!$A$2:$A$9`. */
	source: string;
	message: string;
}

export interface Sheet {
	name: string;
	/** Width in characters and the style of cells that are still empty. */
	columns: { width: number; style?: CellStyle }[];
	rows: Cell[][];
	/** Rows that stay visible while scrolling. */
	frozenRows?: number;
	validations?: ListValidation[];
}

/** A cell as read from a file. `date` = Excel shows this number as a date or time. */
export interface ReadCell {
	value: string | number | boolean;
	date?: boolean;
}
export interface ReadSheet {
	name: string;
	/** Sparse: `rows[r]?.[c]`, both 0-based, matching the row numbers Excel shows minus one. */
	rows: (ReadCell | undefined)[][];
}
export interface ReadWorkbook {
	sheets: ReadSheet[];
	/** The workbook counts dates from 1904 (old Excel for Mac). */
	date1904: boolean;
}

export class SpreadsheetError extends Error {
	constructor(message: string) {
		super(message);
		this.name = "SpreadsheetError";
	}
}

const STYLE_ORDER: CellStyle[] = [
	"normal",
	"title",
	"heading",
	"header",
	"headerRequired",
	"text",
	"money",
	"wrap",
	"note",
];

const STYLES_XML = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<fonts count="5"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="16"/><color rgb="FF115E59"/><name val="Calibri"/></font><font><b/><sz val="12"/><color rgb="FF115E59"/><name val="Calibri"/></font><font><b/><sz val="11"/><color rgb="FFFFFFFF"/><name val="Calibri"/></font><font><sz val="10"/><color rgb="FF475569"/><name val="Calibri"/></font></fonts>
<fills count="4"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FF475569"/><bgColor indexed="64"/></patternFill></fill><fill><patternFill patternType="solid"><fgColor rgb="FF0F766E"/><bgColor indexed="64"/></patternFill></fill></fills>
<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="9">
<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>
<xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/>
<xf numFmtId="0" fontId="2" fillId="0" borderId="0" xfId="0" applyFont="1"/>
<xf numFmtId="49" fontId="3" fillId="2" borderId="0" xfId="0" applyNumberFormat="1" applyFont="1" applyFill="1" applyAlignment="1"><alignment vertical="center" wrapText="1"/></xf>
<xf numFmtId="49" fontId="3" fillId="3" borderId="0" xfId="0" applyNumberFormat="1" applyFont="1" applyFill="1" applyAlignment="1"><alignment vertical="center" wrapText="1"/></xf>
<xf numFmtId="49" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="3" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0" applyAlignment="1"><alignment vertical="top" wrapText="1"/></xf>
<xf numFmtId="0" fontId="4" fillId="0" borderId="0" xfId="0" applyFont="1" applyAlignment="1"><alignment vertical="top" wrapText="1"/></xf>
</cellXfs>
<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>
</styleSheet>`;

/** Characters XML 1.0 forbids; one of them makes Excel refuse the whole file. */
// biome-ignore lint/suspicious/noControlCharactersInRegex: these are what must be removed
const FORBIDDEN = /[\u0000-\u0008\u000b\u000c\u000e-\u001f\ufffe\uffff]/g;

function escapeXml(text: string): string {
	return text
		.replace(FORBIDDEN, "")
		.replace(/&/g, "&amp;")
		.replace(/</g, "&lt;")
		.replace(/>/g, "&gt;")
		.replace(/"/g, "&quot;");
}

/** 0 → A, 25 → Z, 26 → AA. */
export function columnName(index: number): string {
	let name = "";
	for (let n = index + 1; n > 0; n = Math.floor((n - 1) / 26)) {
		name = String.fromCharCode(65 + ((n - 1) % 26)) + name;
	}
	return name;
}

function columnIndex(reference: string): number {
	let index = 0;
	for (const char of reference) {
		const code = char.charCodeAt(0);
		if (code < 65 || code > 90) break;
		index = index * 26 + (code - 64);
	}
	return index - 1;
}

function cellXml(cell: Cell, reference: string, fallback: CellStyle): string {
	const styled: StyledCell =
		cell !== null && typeof cell === "object" ? cell : { value: cell };
	const { value } = styled;
	if (value === null || value === "") return "";
	const style = STYLE_ORDER.indexOf(styled.style ?? fallback);
	if (typeof value === "number") {
		return `<c r="${reference}" s="${style}"><v>${value}</v></c>`;
	}
	return `<c r="${reference}" s="${style}" t="inlineStr"><is><t xml:space="preserve">${escapeXml(value)}</t></is></c>`;
}

function sheetXml(sheet: Sheet, active: boolean): string {
	const pane = sheet.frozenRows
		? `<pane ySplit="${sheet.frozenRows}" topLeftCell="A${sheet.frozenRows + 1}" activePane="bottomLeft" state="frozen"/>`
		: "";
	const cols = sheet.columns
		.map(
			(column, i) =>
				`<col min="${i + 1}" max="${i + 1}" width="${column.width}" style="${STYLE_ORDER.indexOf(column.style ?? "normal")}" customWidth="1"/>`,
		)
		.join("");
	const rows = sheet.rows
		.map((cells, r) => {
			const xml = cells
				.map((cell, c) =>
					cellXml(
						cell,
						`${columnName(c)}${r + 1}`,
						sheet.columns[c]?.style ?? "normal",
					),
				)
				.join("");
			return xml ? `<row r="${r + 1}">${xml}</row>` : "";
		})
		.join("");
	const validations = sheet.validations ?? [];
	const validationXml = validations.length
		? `<dataValidations count="${validations.length}">${validations
				.map((v) => {
					const column = columnName(v.column);
					return `<dataValidation type="list" allowBlank="1" showInputMessage="1" showErrorMessage="1" errorTitle="Pilihan tidak dikenal" error="${escapeXml(v.message.slice(0, 220))}" sqref="${column}${v.firstRow + 1}:${column}${v.lastRow + 1}"><formula1>${escapeXml(v.source)}</formula1></dataValidation>`;
				})
				.join("")}</dataValidations>`
		: "";
	const textColumns = sheet.columns
		.map((column, i) => (column.style === "text" ? columnName(i) : ""))
		.filter(Boolean)
		.map((name) => `${name}1:${name}1048576`)
		.join(" ");
	// Codes are digits on purpose; without this Excel flags every one of them.
	const ignored = textColumns
		? `<ignoredErrors><ignoredError sqref="${textColumns}" numberStoredAsText="1"/></ignoredErrors>`
		: "";
	return `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetPr><pageSetUpPr fitToPage="1"/></sheetPr><sheetViews><sheetView workbookViewId="0"${active ? ' tabSelected="1"' : ""}>${pane}</sheetView></sheetViews><sheetFormatPr defaultRowHeight="15"/><cols>${cols}</cols><sheetData>${rows}</sheetData>${validationXml}<pageSetup paperSize="9" orientation="landscape" fitToWidth="1" fitToHeight="0"/>${ignored}</worksheet>`;
}

/** Build an .xlsx file; the first sheet opens first. */
export function writeWorkbook(sheets: Sheet[]): Uint8Array {
	const numbered = sheets.map((sheet, i) => ({ sheet, id: i + 1 }));
	const files: Record<string, Uint8Array> = {
		"[Content_Types].xml": strToU8(
			`<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>${numbered
				.map(
					({ id }) =>
						`<Override PartName="/xl/worksheets/sheet${id}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>`,
				)
				.join("")}</Types>`,
		),
		"_rels/.rels": strToU8(
			`<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>`,
		),
		"xl/workbook.xml": strToU8(
			`<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>${numbered
				.map(
					({ sheet, id }) =>
						`<sheet name="${escapeXml(sheet.name)}" sheetId="${id}" r:id="rId${id}"/>`,
				)
				.join("")}</sheets></workbook>`,
		),
		"xl/_rels/workbook.xml.rels": strToU8(
			`<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${numbered
				.map(
					({ id }) =>
						`<Relationship Id="rId${id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet${id}.xml"/>`,
				)
				.join(
					"",
				)}<Relationship Id="rId${numbered.length + 1}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>`,
		),
		"xl/styles.xml": strToU8(STYLES_XML),
	};
	for (const { sheet, id } of numbered) {
		files[`xl/worksheets/sheet${id}.xml`] = strToU8(sheetXml(sheet, id === 1));
	}
	return zipSync(files, { level: 6 });
}

/** Unpacked size allowed per part and in total, so a crafted archive cannot fill the memory. */
const MAX_PART_BYTES = 60 * 1024 * 1024;
const MAX_TOTAL_BYTES = 120 * 1024 * 1024;

const ENTITIES: Record<string, string> = {
	amp: "&",
	lt: "<",
	gt: ">",
	quot: '"',
	apos: "'",
};

function decodeXml(text: string): string {
	return text
		.replace(/&(#x[0-9a-f]+|#\d+|\w+);/gi, (whole, name: string) => {
			if (name[0] !== "#") return ENTITIES[name] ?? whole;
			const code =
				name[1] === "x" || name[1] === "X"
					? Number.parseInt(name.slice(2), 16)
					: Number.parseInt(name.slice(1), 10);
			return code <= 0x10ffff ? String.fromCodePoint(code) : "";
		})
		.replace(/_x([0-9a-f]{4})_/gi, (_, hex: string) =>
			String.fromCharCode(Number.parseInt(hex, 16)),
		);
}

function attribute(tag: string, name: string): string | undefined {
	const match = new RegExp(
		`\\s(?:\\w+:)?${name}\\s*=\\s*("([^"]*)"|'([^']*)')`,
	).exec(tag);
	return match ? decodeXml(match[2] ?? match[3] ?? "") : undefined;
}

/** Text of `<t>` runs, without the phonetic hints (`<rPh>`) some files carry. */
function runsText(xml: string): string {
	const visible = xml.replace(/<(?:\w+:)?rPh\b[\s\S]*?<\/(?:\w+:)?rPh>/g, "");
	let out = "";
	for (const match of visible.matchAll(
		/<(?:\w+:)?t(?:\s[^>]*)?>([\s\S]*?)<\/(?:\w+:)?t>/g,
	)) {
		out += decodeXml(match[1]);
	}
	return out;
}

/** Style numbers whose format shows a date or time. */
function dateStyles(xml: string): Set<number> {
	const custom = new Map<number, boolean>();
	for (const match of xml.matchAll(/<(?:\w+:)?numFmt\b[^>]*>/g)) {
		const code = (attribute(match[0], "formatCode") ?? "")
			.replace(/"[^"]*"|\\.|\[[^\]]*\]/g, "")
			.toLowerCase();
		custom.set(Number(attribute(match[0], "numFmtId")), /[ymdhs]/.test(code));
	}
	const out = new Set<number>();
	const xfs = /<(?:\w+:)?cellXfs\b[\s\S]*?<\/(?:\w+:)?cellXfs>/.exec(xml)?.[0];
	let index = 0;
	for (const match of (xfs ?? "").matchAll(/<(?:\w+:)?xf\b[^>]*>/g)) {
		const id = Number(attribute(match[0], "numFmtId") ?? 0);
		const builtIn = (id >= 14 && id <= 22) || (id >= 45 && id <= 47);
		if (custom.get(id) ?? builtIn) out.add(index);
		index += 1;
	}
	return out;
}

function readSheet(
	name: string,
	xml: string,
	shared: string[],
	dates: Set<number>,
): ReadSheet {
	const rows: ReadSheet["rows"] = [];
	let row = -1;
	let column = -1;
	const pattern =
		/<(?:\w+:)?row\b([^>]*)>|<(?:\w+:)?c\b([^>]*?)(?:\/>|>([\s\S]*?)<\/(?:\w+:)?c>)/g;
	for (const match of xml.matchAll(pattern)) {
		if (match[1] !== undefined) {
			const number = Number(attribute(match[1], "r"));
			row = number ? number - 1 : row + 1;
			column = -1;
			continue;
		}
		const tag = match[2] ?? "";
		const reference = attribute(tag, "r");
		column = reference ? columnIndex(reference) : column + 1;
		const content = match[3];
		if (!content || row < 0 || column < 0) continue;
		const type = attribute(tag, "t");
		const raw = /<(?:\w+:)?v(?:\s[^>]*)?>([\s\S]*?)<\/(?:\w+:)?v>/.exec(
			content,
		)?.[1];
		let cell: ReadCell | undefined;
		if (type === "inlineStr") cell = { value: runsText(content) };
		else if (raw === undefined) continue;
		else if (type === "s") cell = { value: shared[Number(raw)] ?? "" };
		else if (type === "b") cell = { value: raw === "1" };
		else if (type === "str" || type === "e" || type === "d") {
			cell = { value: decodeXml(raw) };
		} else {
			const value = Number(raw);
			if (!Number.isFinite(value)) continue;
			cell = dates.has(Number(attribute(tag, "s") ?? 0))
				? { value, date: true }
				: { value };
		}
		if (cell.value === "") continue;
		rows[row] ??= [];
		rows[row][column] = cell;
	}
	return { name, rows };
}

/** Read the visible sheets of an .xlsx file. */
export function readWorkbook(bytes: Uint8Array): ReadWorkbook {
	if (bytes[0] === 0xd0 && bytes[1] === 0xcf) {
		throw new SpreadsheetError(
			"Berkas ini berformat .xls lama atau dikunci kata sandi. Simpan ulang sebagai .xlsx tanpa kata sandi.",
		);
	}
	if (bytes[0] !== 0x50 || bytes[1] !== 0x4b) {
		throw new SpreadsheetError("Berkas ini bukan berkas Excel (.xlsx).");
	}
	let total = 0;
	let files: Record<string, Uint8Array>;
	try {
		files = unzipSync(bytes, {
			filter: (file) => {
				if (!/^\/?xl\/.*\.(xml|rels)$/i.test(file.name)) return false;
				total += file.originalSize;
				if (file.originalSize > MAX_PART_BYTES || total > MAX_TOTAL_BYTES) {
					throw new SpreadsheetError("Isi berkas Excel terlalu besar.");
				}
				return true;
			},
		});
	} catch (error) {
		if (error instanceof SpreadsheetError) throw error;
		throw new SpreadsheetError(
			"Berkas Excel rusak atau tidak lengkap. Unduh ulang templat lalu coba lagi.",
		);
	}
	const part = (path: string): string => {
		const data = files[path] ?? files[`/${path}`];
		return data ? strFromU8(data) : "";
	};
	const workbook = part("xl/workbook.xml");
	if (!workbook) {
		throw new SpreadsheetError("Berkas ini bukan berkas Excel (.xlsx).");
	}
	const targets = new Map<string, string>();
	for (const match of part("xl/_rels/workbook.xml.rels").matchAll(
		/<(?:\w+:)?Relationship\b[^>]*>/g,
	)) {
		const target = attribute(match[0], "Target") ?? "";
		targets.set(
			attribute(match[0], "Id") ?? "",
			target.startsWith("/") ? target.slice(1) : `xl/${target}`,
		);
	}
	const shared = [
		...part("xl/sharedStrings.xml").matchAll(
			/<(?:\w+:)?si\b[^>]*?(?:\/>|>([\s\S]*?)<\/(?:\w+:)?si>)/g,
		),
	].map((match) => runsText(match[1] ?? ""));
	const dates = dateStyles(part("xl/styles.xml"));
	const sheets: ReadSheet[] = [];
	for (const match of workbook.matchAll(/<(?:\w+:)?sheet\b[^>]*>/g)) {
		if ((attribute(match[0], "state") ?? "visible") !== "visible") continue;
		const relation = /\s\w+:id\s*=\s*["']([^"']*)["']/.exec(match[0])?.[1];
		const xml = part(targets.get(relation ?? "") ?? "");
		if (xml) {
			sheets.push(
				readSheet(attribute(match[0], "name") ?? "", xml, shared, dates),
			);
		}
	}
	const pr = /<(?:\w+:)?workbookPr\b[^>]*>/.exec(workbook)?.[0] ?? "";
	return {
		sheets,
		date1904: ["1", "true"].includes(attribute(pr, "date1904") ?? ""),
	};
}

/** Read CSV text; the separator (`,`, `;`, or tab) is taken from the first line. */
export function readCsv(text: string): ReadWorkbook {
	const input = text.replace(/^\ufeff/, "");
	const firstLine = input.slice(0, input.search(/\r|\n|$/));
	const separator = [";", "\t", ","].reduce((best, candidate) =>
		firstLine.split(candidate).length > firstLine.split(best).length
			? candidate
			: best,
	);
	const rows: ReadSheet["rows"] = [];
	let cells: (ReadCell | undefined)[] = [];
	let value = "";
	let quoted = false;
	const endCell = () => {
		cells.push(value === "" ? undefined : { value });
		value = "";
	};
	const endRow = () => {
		endCell();
		rows.push(cells);
		cells = [];
	};
	for (let i = 0; i < input.length; i++) {
		const char = input[i];
		if (quoted) {
			if (char !== '"') value += char;
			else if (input[i + 1] === '"') {
				value += '"';
				i += 1;
			} else quoted = false;
		} else if (char === '"' && value === "") quoted = true;
		else if (char === separator) endCell();
		else if (char === "\n") endRow();
		else if (char !== "\r") value += char;
		else if (input[i + 1] !== "\n") endRow();
	}
	if (value !== "" || cells.length) endRow();
	return { sheets: [{ name: "Data", rows }], date1904: false };
}
