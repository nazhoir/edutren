// Turunkan definisi field form/daftar dari skema + override konfigurasi modul.
import { columnLabel, enumLabel, LONG_TEXT_COLUMNS, SECRET_COLUMNS, SYSTEM_COLUMNS } from "../core/labels";
import type { FieldDef, InputKind } from "../core/types";
import type { InstitutionCategory } from "@edutren/i18n-terms";
import { type SchemaColumn, SCHEMA } from "../data/schema";
import { MEMBER_NUMBER_LABEL } from "../data/units";
import { ACTIONS, statusField } from "../data/workflows";
import { demo } from "../state/demo.svelte";
import type { ViewConfig } from "./types";

/** Kolom yang hanya bermakna di jenis lembaga tertentu (disembunyikan di form/detail lembaga lain). */
const CATEGORY_ONLY: Record<string, InstitutionCategory[]> = {
	boarding_status: ["PESANTREN"],
	study_program_id: ["HIGHER_ED"],
	entry_year: ["HIGHER_ED"],
	advisor_employee_id: ["HIGHER_ED"],
	nisn: ["FORMAL"],
	nidn: ["HIGHER_ED"],
	functional_position: ["HIGHER_ED"],
};

function relevant(table: string, column: string): boolean {
	if (table !== "mod_students" && table !== "mod_employees" && table !== "ppdb_applications") return true;
	const only = CATEGORY_ONLY[column];
	return !only || demo.activeUnitId === "all" || only.includes(demo.institution);
}

/** Label kolom yang bergantung pada jenis lembaga (NIS/NIM/nomor santri, rombel/kelas). */
function dynamicLabel(table: string, column: string): string | undefined {
	if (column === "nis" && (table === "mod_students" || table === "stu_transfers")) return MEMBER_NUMBER_LABEL[demo.institution];
	if (column === "study_group_id" && table === "mod_students") return demo.institution === "HIGHER_ED" ? "Kelas angkatan" : demo.institution === "PESANTREN" ? "Kelas pengajian" : demo.institution === "DINIYAH" ? "Kelas diniyah" : demo.institution === "NON_FORMAL" ? "Kelas angkatan" : "Rombel";
	if (column === "member_number" && table === "mod_employees") return "Nomor induk pegawai lembaga";
	return undefined;
}

/** Kolom yang diisi sistem/aksi, bukan diketik pengguna di form tambah/ubah. */
export const AUTO_COLUMNS = new Set([
	"invoice_number", "journal_number", "sale_number", "registration_number", "requester_id", "requested_by_user_id", "paid_by_user_id",
	"created_by", "signed_by", "signed_at", "actor_user_id", "decided_by", "decided_at", "authorized_by", "granted_by", "granted_at",
	"idempotency_key", "client_nonce", "sha256_hex", "pdf_sha256", "receipt_sha256", "verification_url", "qr_payload", "qr_token",
	"card_version", "validation_token", "generated_at", "transport_status", "transport_attempts", "synced_at", "applied_at", "voided_at",
	"void_reason", "published_at", "completed_at", "verified_at", "verified_by", "read_at", "cast_at", "has_voted", "balance_minor",
	"spent_today_minor", "spending_date", "pin_failed_count", "pin_locked_until", "paid_minor", "current_step", "total_rows", "error_rows",
	"errors", "started_at", "finished_at", "last_error", "preflight_passed", "reversed_by_journal_id", "reverses_journal_id",
	"duplicate_of_claim_id", "converted_employee_id", "sign_document_id", "approval_id", "ip_address", "user_agent", "revoked_at",
	"revoked_by", "revocation_note", "validated_at", "published_lesson_id", "sk_letter_id", "sk_issued_at", "person_id", "score_simulation",
	"issued_at", "returned_at", "returned_on", "decided_on", "last_login_at", "fine_amount", "fine_amount_minor", "local_uuid", "pddikti_uuid",
	"embargo_until_auto", "review_note", "letter_number", "channel", "is_superadmin",
]);

/** Rujukan tanpa FK di database tetapi bermakna sama. */
const IMPLICIT_REFS: Record<string, string> = {
	employee_id: "mod_employees",
	student_id: "mod_students",
	leader_employee_id: "mod_employees",
	dean_employee_id: "mod_employees",
	head_employee_id: "mod_employees",
	dpl_employee_id: "mod_employees",
	thesis_id: "pt_theses",
	approval_id: "mod_approval_requests",
	published_lesson_id: "lms_lessons",
	teaching_module_id: "cur_teaching_modules",
};

const PERSON_TABLES = new Set(["mod_students", "mod_employees", "core_persons"]);

export function refOf(column: SchemaColumn): string | undefined {
	return column.ref ?? IMPLICIT_REFS[column.name];
}

function kindOf(column: SchemaColumn): InputKind {
	const ref = refOf(column);
	if (ref) return PERSON_TABLES.has(ref) ? "person" : "entity";
	if (column.name === "person_id") return "person";
	switch (column.kind) {
		case "enum":
			return (column.enum?.length ?? 0) <= 3 ? "radio" : "select";
		case "money":
			return "money";
		case "int":
			return /_minute$/.test(column.name) ? "time" : "number";
		case "decimal":
			return "decimal";
		case "bool":
			return "switch";
		case "date":
			return "date";
		case "datetime":
			return "datetime";
		case "time":
			return "time";
		case "json":
			return "json";
		case "bytes":
			return "file";
		case "uuid":
			return "text";
		default:
			if (/(_key|_file_key)$/.test(column.name)) return "file";
			if (/email/.test(column.name)) return "email";
			if (/phone/.test(column.name)) return "tel";
			if (/_url$/.test(column.name) || column.name === "ojs_url") return "url";
			if (LONG_TEXT_COLUMNS.has(column.name)) return "textarea";
			return "text";
	}
}

function isWorkflowStatus(table: string, name: string): boolean {
	const field = statusField(table);
	if (field !== name) return false;
	return (ACTIONS[table] ?? []).some((a) => a.to !== undefined);
}

export function fieldFor(view: ViewConfig, column: SchemaColumn): FieldDef {
	const override = view.fields?.[column.name] ?? {};
	const kind = override.kind ?? kindOf(column);
	const ref = override.ref ?? refOf(column);
	const options = override.options ?? column.enum?.map((value) => ({ value, label: enumLabel(value) }));
	return {
		name: column.name,
		label: override.label ?? dynamicLabel(view.table, column.name) ?? columnLabel(column.name),
		kind,
		column,
		required: override.required ?? (column.required && !AUTO_COLUMNS.has(column.name)),
		readonly: override.readonly,
		hidden: override.hidden,
		options,
		ref,
		placeholder: override.placeholder,
		hint: override.hint,
		min: override.min ?? (kind === "money" || kind === "number" ? 0 : undefined),
		max: override.max,
		maxLength: override.maxLength,
		pattern: override.pattern,
		patternMessage: override.patternMessage,
		accept: override.accept,
		rows: override.rows,
		span: override.span ?? (kind === "textarea" || kind === "richtext" || kind === "json" || kind === "tags" ? 2 : 1),
		initial: override.initial,
	};
}

/** Field untuk form tambah/ubah, sesuai urutan bagian form (bila ada). */
export function formFields(view: ViewConfig, mode: "create" | "edit"): { title: string; description?: string; fields: FieldDef[] }[] {
	const table = SCHEMA[view.table];
	if (!table) return [];
	const usable = (col: SchemaColumn): boolean => {
		const override = view.fields?.[col.name];
		if (override?.hidden === true || SYSTEM_COLUMNS.has(col.name) || !relevant(view.table, col.name)) return false;
		if (override && (override.hidden === false || override.kind)) return true;
		if (SECRET_COLUMNS.has(col.name) || AUTO_COLUMNS.has(col.name)) return false;
		if (col.kind === "json" || col.kind === "bytes") return false;
		return !isWorkflowStatus(view.table, col.name);
	};
	const byName = new Map(table.columns.map((c) => [c.name, c]));
	const sections = view.form ?? [{ title: view.singular, fields: table.columns.filter(usable).map((c) => c.name) }];
	return sections
		.map((section) => ({
			title: section.title,
			description: section.description,
			fields: section.fields
				.map((name) => byName.get(name))
				.filter((col): col is SchemaColumn => !!col && usable(col))
				.map((col) => {
					const field = fieldFor(view, col);
					// NIK adalah kunci data orang; koreksi lewat data orang, bukan form modul.
					return mode === "edit" && field.name === "nik" ? { ...field, readonly: true, hint: "NIK tidak dapat diubah di sini; koreksi lewat data orang oleh admin." } : field;
				}),
		}))
		.filter((section) => section.fields.length > 0);
}

/** Semua field untuk tampilan detail (termasuk kolom otomatis, tanpa rahasia). */
export function detailFields(view: ViewConfig): FieldDef[] {
	const table = SCHEMA[view.table];
	if (!table) return [];
	return table.columns
		.filter((c) => !["id", "scope_type", "scope_id"].includes(c.name) && !SECRET_COLUMNS.has(c.name) && c.kind !== "bytes" && relevant(view.table, c.name))
		.map((c) => fieldFor(view, c))
		.filter((f) => f.hidden !== true || f.name === "person_id");
}

export function listColumns(view: ViewConfig): FieldDef[] {
	const table = SCHEMA[view.table];
	if (!table) return [];
	const byName = new Map(table.columns.map((c) => [c.name, c]));
	const names =
		view.columnsBy?.[demo.institution] ??
		view.columns ??
		table.columns
			.filter((c) => !SYSTEM_COLUMNS.has(c.name) && !SECRET_COLUMNS.has(c.name) && c.kind !== "json" && c.kind !== "bytes" && !LONG_TEXT_COLUMNS.has(c.name))
			.slice(0, 6)
			.map((c) => c.name);
	return names.map((n) => byName.get(n)).filter((c): c is SchemaColumn => !!c).map((c) => fieldFor(view, c));
}

export function filterFields(view: ViewConfig): FieldDef[] {
	const table = SCHEMA[view.table];
	if (!table) return [];
	const names = view.filters ?? table.columns.filter((c) => c.kind === "enum").map((c) => c.name);
	return names
		.map((n) => table.columns.find((c) => c.name === n))
		.filter((c): c is SchemaColumn => !!c)
		.map((c) => fieldFor(view, c));
}

export function searchFieldNames(view: ViewConfig): string[] {
	if (view.search) return view.search;
	const table = SCHEMA[view.table];
	return (table?.columns ?? []).filter((c) => ["full_name", "name", "title", "code", "label"].includes(c.name)).map((c) => c.name);
}
