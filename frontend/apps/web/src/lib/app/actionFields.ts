// Field builders and bodies shared by the row actions of every module (`lib/modules/*/actions.ts`).
import { enumLabel, type Row } from "../shared/core/index";
import type { ActionField, RowAction } from "./actions";
import { cellText } from "./import/values";
import { readCsv } from "./import/xlsx";
import {
	type AnswerDraft,
	answersFor,
	draftOf,
	emptyAnswers,
} from "../modules/web/question";
import { holds, type Rights } from "./data/writeAccess";

export const isBlank = (value: unknown) =>
	value === null ||
	value === undefined ||
	(typeof value === "string" && !value.trim());

export const today = () =>
	new Date(Date.now() + 7 * 3_600_000).toISOString().slice(0, 10);

export const STATUS_FIELD: Record<string, string> = {
	pt_theses: "stage",
	mod_applicants: "stage",
};

export const statusField = (table: string): string =>
	STATUS_FIELD[table] ?? "status";

/** Status choice field for `…/status` and `…/stage` actions. */
export function statusFieldOf(
	name: string,
	label: string,
	options: string[],
	initial?: (row: Row) => unknown,
	/** Table whose words for the codes apply. */
	table?: string,
): ActionField {
	return {
		name,
		label,
		kind: options.length <= 3 ? "radio" : "select",
		required: true,
		options: options.map((value) => ({
			value,
			label: enumLabel(value, table && `${table}.${name}`),
		})),
		initial,
	};
}

export const reason = (label = "Alasan"): ActionField => ({
	name: "reason",
	label,
	kind: "textarea",
	required: true,
});
export const note = (label = "Catatan"): ActionField => ({
	name: "note",
	label,
	kind: "textarea",
	required: false,
});
/** Cashiers close their own drawer; the shop manager may help with anyone's. */
export const ownDrawer = (row: Row, rights: Rights): boolean =>
	holds(rights, "STORE_MANAGE") || row.cashier_user_id === rights.userId;
/** Cash of a counted drawer that did not go back to buyers since. */
export const leftToDeposit = (row: Row): number =>
	Number(row.closing_cash_minor ?? 0) - Number(row.voided_cash_minor ?? 0);
export const money = (
	name = "amount_minor",
	label = "Jumlah",
): ActionField => ({
	name,
	label,
	kind: "money",
	required: true,
});
/** The amounts of a payslip that someone types; the server derives the rest. */
export const payslipFields = (stored = false): ActionField[] => {
	const from = (name: string) => (row: Row) => (stored ? row[name] : 0);
	return [
		{ ...money("base_minor", "Gaji pokok"), initial: from("base_minor") },
		{
			name: "teaching_hours",
			label: "Jam mengajar",
			kind: "number",
			required: true,
			initial: from("teaching_hours"),
		},
		{
			name: "substitute_hours",
			label: "Jam menggantikan",
			kind: "number",
			required: true,
			initial: from("substitute_hours"),
		},
	];
};
export const decision = (): ActionField => ({
	name: "decision",
	label: "Keputusan",
	kind: "radio",
	required: true,
	options: [
		{ value: "APPROVED", label: "Setujui" },
		{ value: "REJECTED", label: "Tolak" },
	],
});

/** The fields of one exam question, empty or filled from the stored question. */
export const questionFields = (stored = false): ActionField[] => [
	{
		name: "question_type",
		label: "Jenis soal",
		kind: "select",
		required: true,
		options: [
			{ value: "SINGLE_CHOICE", label: "Pilihan ganda tunggal" },
			{ value: "MULTIPLE_CHOICE", label: "Pilihan ganda jamak" },
			{ value: "MATCHING", label: "Menjodohkan" },
			{ value: "SHORT_ANSWER", label: "Isian singkat" },
			{ value: "ESSAY", label: "Esai" },
		],
		initial: (row) => (stored ? row.question_type : "SINGLE_CHOICE"),
	},
	{
		name: "media_key",
		label: "Gambar atau audio (opsional)",
		kind: "file",
		accept: "image/*,audio/mpeg",
		required: false,
		initial: (row) => (stored ? (row.media_key ?? "") : ""),
	},
	{
		name: "prompt",
		label: "Pertanyaan",
		kind: "textarea",
		required: true,
		initial: (row) => (stored ? row.prompt : ""),
	},
	{
		name: "answers",
		label: "Jawaban",
		kind: "answers",
		required: true,
		initial: (row) => (stored ? draftOf(row) : emptyAnswers()),
	},
];

export const questionBody: RowAction["toBody"] = ({ answers, ...rest }) => {
	const prompt = String(rest.prompt ?? "").trim();
	const result = answersFor(
		String(rest.question_type ?? ""),
		answers as AnswerDraft,
	);
	const errors: Record<string, string> = {};
	if (!prompt) errors.prompt = "Pertanyaan wajib diisi.";
	if ("error" in result) errors.answers = result.error;
	if ("error" in result || !prompt) return { errors };
	return { body: { ...rest, prompt, ...result } };
};

export const PURCHASE_STATUS = {
	method: "post",
	path: "/api/v1/pos/purchases/{id}/status",
} as const;
export const PURCHASE_PAYMENT = {
	method: "post",
	path: "/api/v1/pos/purchases/{id}/payment",
} as const;

/**
 * Actions per table. Labels & fields follow the handlers' real DTOs; `from` follows the flow rules
 * the module writes. Actions without inputs still have a confirmation so they are not pressed by accident.
 */

/** Pasted spreadsheet rows as the rows of a sync job; the first line names the columns. */
export function syncJobBody(
	values: Record<string, unknown>,
	row: Row,
): { body: Record<string, unknown> } | { errors: Record<string, string> } {
	const [header = [], ...lines] = readCsv(String(values.sheet ?? "").trim())
		.sheets[0].rows;
	const names = header.map((cell) => cellText(cell).trim());
	if (!names.length || names.some((name) => !name))
		return {
			errors: { sheet: "Baris pertama harus berisi nama semua kolom." },
		};
	const rows = lines
		.map((line) => names.map((_, index) => cellText(line[index]).trim()))
		.filter((line) => line.some(Boolean))
		.map((line) =>
			Object.fromEntries(names.map((name, index) => [name, line[index]])),
		);
	if (!rows.length)
		return { errors: { sheet: "Belum ada baris data di bawah nama kolom." } };
	return { body: { config_id: row.id, direction: "PUSH", rows } };
}
