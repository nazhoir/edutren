// The downloadable workbook: "Panduan" (how to fill it in), "Data" (the empty table), and
// "Referensi" (choices and existing data, also used by the drop-down lists).

import { num } from "../../shared/core/format";
import type { ImportColumn } from "./columns";
import type { ReferenceList } from "./references";
import {
	DATA_SHEET,
	type ImportPlan,
	type ImportRow,
	MAX_ROWS,
	NOTE_HEADER,
} from "./sheet";
import { cellText, fromSerial } from "./values";
import {
	type Cell,
	type CellStyle,
	columnName,
	type ListValidation,
	type Sheet,
	writeWorkbook,
} from "./xlsx";

const REFERENCE_SHEET = "Referensi";

const KIND_LABEL: Record<ImportColumn["kind"], string> = {
	text: "Teks",
	integer: "Angka bulat",
	decimal: "Angka",
	money: "Rupiah",
	date: "Tanggal",
	datetime: "Tanggal dan jam",
	time: "Jam",
	choice: "Pilihan",
	boolean: "Ya atau Tidak",
	reference: "Nama data yang sudah ada",
	list: "Daftar",
};

const KIND_HELP: Partial<Record<ImportColumn["kind"], string>> = {
	money: "Tulis angka rupiah tanpa sen.",
	date: "Urutan hari/bulan/tahun.",
	datetime: "Hari/bulan/tahun lalu jam (WIB).",
	time: "Format 24 jam.",
	list: "Pisahkan dengan koma.",
};

const KIND_EXAMPLE: Partial<Record<ImportColumn["kind"], string>> = {
	integer: "10",
	decimal: "7,5",
	money: "150000",
	date: "31/12/2010",
	datetime: "31/12/2026 07:30",
	time: "07:30",
	boolean: "Ya",
};

function styleOf(column: ImportColumn): CellStyle {
	// Dates stay text: Excel would swap day and month on a computer with US settings.
	if (column.kind === "money") return "money";
	return column.kind === "integer" || column.kind === "decimal"
		? "normal"
		: "text";
}

function widthOf(column: ImportColumn): number {
	const base =
		{ reference: 28, choice: 22, text: 20 }[column.kind as string] ?? 16;
	return Math.min(40, Math.max(base, column.label.length + 4));
}

function choicesOf(column: ImportColumn): string[] {
	if (column.kind === "boolean") return ["Ya", "Tidak"];
	return (column.options ?? []).map((option) => option.label);
}

function exampleOf(column: ImportColumn, references: ReferenceList[]): string {
	if (column.example) return column.example;
	if (column.kind === "choice") return choicesOf(column)[0] ?? "";
	if (column.kind === "reference") {
		return (
			references.find((list) => list.table === column.ref)?.options[0]?.label ??
			""
		);
	}
	return KIND_EXAMPLE[column.kind] ?? "";
}

export function columnHelp(column: ImportColumn): string {
	const parts: string[] = [];
	if (column.kind === "choice") {
		const choices = choicesOf(column);
		parts.push(
			choices.length <= 8
				? `Pilih: ${choices.join(", ")}.`
				: `Pilih dari daftar di lembar ${REFERENCE_SHEET}.`,
		);
	}
	if (column.kind === "reference") {
		parts.push(
			`Pilih dari daftar, atau salin namanya dari lembar ${REFERENCE_SHEET}.`,
		);
	}
	if (column.hint)
		parts.push(/[.!?]$/.test(column.hint) ? column.hint : `${column.hint}.`);
	const help = KIND_HELP[column.kind];
	if (help) parts.push(help);
	if (column.min !== undefined && column.max !== undefined) {
		parts.push(`Antara ${column.min} dan ${column.max}.`);
	}
	if (column.fallback !== undefined && column.fallback !== null) {
		const label =
			column.options?.find((o) => o.value === String(column.fallback))?.label ??
			(typeof column.fallback === "boolean"
				? column.fallback
					? "Ya"
					: "Tidak"
				: column.kind === "date"
					? "tanggal hari ini"
					: column.kind === "money"
						? String(Number(column.fallback) / 100)
						: String(column.fallback));
		parts.push(`Bila kosong: ${label}.`);
	}
	return parts.join(" ");
}

function guideSheet(
	plan: ImportPlan,
	title: string,
	workspace: string,
	references: ReferenceList[],
	hasLists: boolean,
): Sheet {
	const wrap = (value: string): Cell => ({ value, style: "wrap" });
	const steps = [
		`Isi lembar "${DATA_SHEET}" mulai baris ke-2. Satu baris untuk satu data.`,
		"Kolom berjudul hijau dengan tanda * wajib diisi. Kolom abu-abu boleh dikosongkan.",
		"Jangan mengubah tulisan pada baris judul. Kolom yang tidak dipakai boleh dihapus.",
		...(hasLists
			? [
					`Kolom pilihan punya daftar di selnya. Isi lengkap daftar itu ada di lembar "${REFERENCE_SHEET}".`,
				]
			: []),
		"Bila menyalin dari berkas lain, tempel sebagai nilai (Paste Values) supaya angka nol di depan dan NIK tidak berubah.",
		`Simpan sebagai .xlsx, lalu unggah di halaman impor. Maksimal ${num(MAX_ROWS)} baris per berkas.`,
		"Setelah diunggah, isi berkas diperiksa dulu. Data baru tersimpan setelah Anda menekan tombol Simpan.",
	];
	const rows: Cell[][] = [
		[{ value: `Panduan impor ${title}`, style: "title" }],
		[{ value: workspace, style: "note" }],
		[],
		[{ value: "Cara mengisi", style: "heading" }],
		...steps.map((step, i): Cell[] => [`${i + 1}. ${step}`]),
	];
	if (plan.spec.notes?.length) {
		rows.push([], [{ value: "Perlu diperhatikan", style: "heading" }]);
		for (const note of plan.spec.notes) rows.push([`• ${note}`]);
	}
	rows.push(
		[],
		[{ value: "Penjelasan kolom", style: "heading" }],
		["Kolom", "Wajib", "Jenis isian", "Cara mengisi", "Contoh"].map(
			(value): Cell => ({ value, style: "header" }),
		),
		...plan.columns.map((column): Cell[] => [
			wrap(column.label),
			wrap(column.required ? "Ya" : "Tidak"),
			wrap(KIND_LABEL[column.kind]),
			wrap(columnHelp(column)),
			wrap(exampleOf(column, references)),
		]),
	);
	return {
		name: "Panduan",
		columns: [
			{ width: 30 },
			{ width: 9 },
			{ width: 24 },
			{ width: 70 },
			{ width: 28 },
		],
		rows,
	};
}

interface ReferenceColumn {
	key: string;
	title: string;
	values: string[];
	hints?: string[];
}

function referenceColumns(
	plan: ImportPlan,
	references: ReferenceList[],
): ReferenceColumn[] {
	const out: ReferenceColumn[] = [];
	for (const column of plan.columns) {
		if (column.kind === "reference") {
			const list = references.find((item) => item.table === column.ref);
			if (!list || out.some((item) => item.key === list.table)) continue;
			out.push({
				key: list.table,
				title: list.title,
				values: list.options.map((option) => option.label),
				hints: list.options.some((option) => option.hint)
					? list.options.map((option) => option.hint)
					: undefined,
			});
		} else if (column.kind === "choice" || column.kind === "boolean") {
			out.push({
				key: column.name,
				title: column.label,
				values: choicesOf(column),
			});
		}
	}
	return out;
}

export interface TemplateOptions {
	title: string;
	/** Shown under the title, e.g. the institution name. */
	workspace: string;
	references: ReferenceList[];
	/** Rows to put back into the sheet with their problems (the correction file). */
	rows?: ImportRow[];
}

export function buildTemplate(
	plan: ImportPlan,
	options: TemplateOptions,
): Uint8Array {
	const { references, rows = [] } = options;
	const lists = referenceColumns(plan, references);
	const referenceSheet: Sheet = {
		name: REFERENCE_SHEET,
		columns: [],
		rows: [],
		frozenRows: 1,
	};
	const sources = new Map<string, string>();
	const put = (row: number, column: number, cell: Cell) => {
		referenceSheet.rows[row] ??= [];
		const line = referenceSheet.rows[row];
		while (line.length < column) line.push(null);
		line[column] = cell;
	};
	for (const list of lists) {
		const at = referenceSheet.columns.length;
		referenceSheet.columns.push({
			width: Math.min(
				44,
				Math.max(
					16,
					list.title.length + 2,
					...list.values.slice(0, 200).map((v) => v.length + 2),
				),
			),
			style: "text",
		});
		put(0, at, { value: list.title, style: "headerRequired" });
		list.values.forEach((value, i) => {
			put(i + 1, at, value);
		});
		if (list.hints) {
			referenceSheet.columns.push({ width: 20, style: "text" });
			put(0, at + 1, { value: "Keterangan", style: "header" });
			list.hints.forEach((hint, i) => {
				put(i + 1, at + 1, hint);
			});
		}
		if (list.values.length) {
			const name = columnName(at);
			sources.set(
				list.key,
				`${REFERENCE_SHEET}!$${name}$2:$${name}$${list.values.length + 1}`,
			);
		}
	}
	for (let i = 0; i < referenceSheet.rows.length; i++)
		referenceSheet.rows[i] ??= [];

	const validations: ListValidation[] = [];
	plan.columns.forEach((column, index) => {
		const source = sources.get(
			column.kind === "reference" ? (column.ref ?? "") : column.name,
		);
		if (!source) return;
		validations.push({
			column: index,
			firstRow: 1,
			lastRow: MAX_ROWS,
			source,
			message: `Pilih dari daftar. Isi lengkapnya ada di lembar ${REFERENCE_SHEET}.`,
		});
	});
	const header: Cell[] = plan.columns.map((column) => ({
		value: column.required ? `${column.label} *` : column.label,
		style: column.required ? "headerRequired" : "header",
	}));
	const columns: Sheet["columns"] = plan.columns.map((column) => ({
		width: widthOf(column),
		style: styleOf(column),
	}));
	if (rows.length) {
		header.push({ value: NOTE_HEADER, style: "header" });
		columns.push({ width: 70, style: "text" });
	}
	const data: Sheet = {
		name: DATA_SHEET,
		columns,
		frozenRows: 1,
		validations,
		rows: [
			header,
			...rows.map((row): Cell[] => [
				...plan.columns.map((column, i) => correctionCell(column, row, i)),
				row.issues
					.map((issue) =>
						issue.column ? `${issue.column}: ${issue.message}` : issue.message,
					)
					.join(" "),
			]),
		],
	};
	const guide = guideSheet(
		plan,
		options.title,
		options.workspace,
		references,
		lists.length > 0,
	);
	const sheets = [guide, data];
	if (lists.length) sheets.push(referenceSheet);
	// A correction file opens on the rows to fix.
	return writeWorkbook(
		rows.length ? [data, guide, ...sheets.slice(2)] : sheets,
	);
}

function correctionCell(
	column: ImportColumn,
	row: ImportRow,
	index: number,
): Cell {
	const cell = row.cells[index];
	if (!cell) return null;
	if (typeof cell.value === "number") {
		if (cell.date) {
			const { date, minutes } = fromSerial(cell.value);
			const time = `${String(Math.floor(minutes / 60)).padStart(2, "0")}:${String(minutes % 60).padStart(2, "0")}`;
			const local = date.split("-").reverse().join("/");
			if (column.kind === "time") return time;
			return column.kind === "datetime" ? `${local} ${time}` : local;
		}
		return styleOf(column) === "text" ? String(cell.value) : cell.value;
	}
	return cellText(cell);
}
