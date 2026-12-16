// API tiruan di atas penyimpanan memori. Bentuk fungsi mengikuti endpoint target
// (GET daftar/detail, POST tambah, PATCH ubah, POST aksi, POST bulk, impor dry-run).
import { enumLabel } from "../core/labels";
import { approvalPolicy } from "../core/customRoles.svelte";
import { featureKey, roleByCode } from "../core/permissions";
import type { BulkResult, FieldDef, ListParams, Row } from "../core/types";
import { formFields } from "../modules/fields";
import type { ViewConfig } from "../modules/types";
import { ApiError } from "../state/query.svelte";
import { demo } from "../state/demo.svelte";
import { db } from "./db.svelte";
import { SCHEMA } from "./schema";
import { inUnit, writeBlockedReason } from "./scope";
import { ALL_UNITS } from "./units";
import { holderName, refLabel, titleOf } from "./titles";
import { availableActions, notifyRole, statusField, type RowAction } from "./workflows";

export interface ListResult {
	items: Row[];
	total: number;
	/** Jumlah per nilai status (untuk tab status). */
	counts: Record<string, number>;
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

function text(value: unknown): string {
	return value === null || value === undefined ? "" : String(value).toLowerCase();
}

function searchable(view: ViewConfig, row: Row, fields: string[]): string {
	const parts = fields.map((f) => text(row[f]));
	for (const col of SCHEMA[view.table]?.columns ?? []) {
		if (col.ref && ["student_id", "employee_id", "person_id"].includes(col.name)) parts.push(text(refLabel(col.ref, row[col.name])));
	}
	if ("person_id" in row) parts.push(text(holderName(row.person_id, row.person_type)));
	return parts.join(" ");
}

export function listRows(view: ViewConfig, params: ListParams & { searchFields?: string[]; archived?: boolean } = {}): ListResult {
	const field = statusField(view.table);
	let rows = db.all(view.table);
	const unit = demo.activeUnitId;
	if (unit !== ALL_UNITS) rows = rows.filter((r) => inUnit(view.table, r, unit));
	if (view.scope) rows = rows.filter(view.scope);
	if (params.where) rows = rows.filter(params.where);
	rows = rows.filter((r) => (params.archived ? r._archived === true : r._archived !== true));
	const q = params.q?.trim().toLowerCase();
	if (q) rows = rows.filter((r) => searchable(view, r, params.searchFields ?? []).includes(q));
	const filters = Object.entries(params.filters ?? {}).filter(([, v]) => v !== "" && v !== undefined);
	const counts: Record<string, number> = {};
	const filtered = rows.filter((r) =>
		filters.every(([k, v]) => {
			if (k === field) return true;
			return String(r[k] ?? "") === v;
		}),
	);
	if (field) for (const r of filtered) counts[String(r[field])] = (counts[String(r[field])] ?? 0) + 1;
	let items = filtered.filter((r) => filters.every(([k, v]) => k !== field || String(r[k] ?? "") === v));
	const sort = params.sort ?? view.sort;
	if (sort) {
		const dir = sort.dir === "asc" ? 1 : -1;
		items = [...items].sort((a, b) => {
			const av = a[sort.field];
			const bv = b[sort.field];
			if (av === bv) return 0;
			if (av === null || av === undefined) return 1;
			if (bv === null || bv === undefined) return -1;
			return (typeof av === "number" && typeof bv === "number" ? av - bv : String(av).localeCompare(String(bv), "id")) * dir;
		});
	}
	return { items, total: items.length, counts };
}

export function getRow(table: string, id: string): Row {
	const row = db.get(table, id);
	if (!row) throw new ApiError(404, "NOT_FOUND", "Data tidak ditemukan pada ruang kerja ini. Mungkin sudah dihapus atau Anda membuka tautan lama.");
	return row;
}

const ACTION_LABEL: Record<"create" | "edit" | "delete", string> = { create: "tambah", edit: "ubah", delete: "hapus" };

function requireFeature(view: ViewConfig, action: "create" | "edit" | "delete"): void {
	if (!demo.canFeature(view, action)) throw new ApiError(403, "PERMISSION_DENIED", `Peran ${demo.roleLabel} tidak memiliki akses ${ACTION_LABEL[action]} pada ${view.label.toLowerCase()}.`);
}

/**
 * Tahan perubahan menjadi permintaan persetujuan berjenjang bila kebijakan fitur
 * mewajibkannya dan pengguna tidak memegang izin memutuskan. Database tidak disentuh
 * sampai langkah terakhir disetujui (lihat applyApprovalEffect).
 */
function queueChange(view: ViewConfig, action: "create" | "edit" | "delete", entityId: string, values: Record<string, unknown>, title: string): PendingChange | null {
	const policy = approvalPolicy(featureKey(view));
	if (!policy || !policy.actions.includes(action) || demo.can("APPROVE")) return null;
	const scopeId = demo.activeUnitId === ALL_UNITS ? "unit-sma" : demo.activeUnitId;
	const request = db.insert("mod_approval_requests", {
		scope_type: "INSTITUTION",
		scope_id: scopeId,
		module_code: view.module ?? "core",
		entity_id: entityId,
		stage: `CRUD_${action.toUpperCase()}`,
		status: "PENDING",
		requester_id: db.persona.adminUserId,
		decided_by: null,
		decided_at: null,
		category_id: null,
		current_step: 1,
		feature_key: featureKey(view),
		action,
		payload: { table: view.table, values },
		title,
	});
	const chain = policy.steps.map((code) => roleByCode(code).label).join(" → ");
	notifyRole(policy.steps[0] ?? "PRINCIPAL", title, "/demo/admin/modules/approvals/kotak-masuk", `Diajukan oleh ${demo.roleLabel}; ${policy.steps.length} langkah: ${chain}.`);
	db.insert("core_audit_logs", { user_id: db.persona.adminUserId, module_code: view.module ?? "core", action: `CRUD_${action.toUpperCase()}_REQUESTED`, entity: view.table, entity_id: entityId, detail: title, ip_address: "10.10.0.15" });
	return { pending: true, request, message: `Pengajuan dikirim; menunggu ${policy.steps.length} langkah persetujuan: ${chain}.` };
}

/** Baris baru masuk ke lembaga aktif; tampilan seluruh yayasan tidak boleh membuat data lembaga. */
function scopeForNew(table: string): Record<string, unknown> {
	if (!SCHEMA[table]?.columns.some((c) => c.name === "scope_id")) return {};
	const unit = demo.activeUnitId;
	if (unit === ALL_UNITS) throw new ApiError(422, "UNIT_REQUIRED", "Pilih lembaga terlebih dahulu di bilah atas; data dicatat per lembaga.");
	return { scope_type: "INSTITUTION", scope_id: unit };
}

/** Baris hanya boleh diubah dari lembaga pemiliknya (atau tampilan yayasan untuk data yayasan). */
function requireWritableRow(table: string, row: Row): void {
	const reason = writeBlockedReason(table, row);
	if (!reason) return;
	const multi = demo.activeUnitId === ALL_UNITS;
	throw new ApiError(multi ? 422 : 403, multi ? "UNIT_REQUIRED" : "OUT_OF_SCOPE", reason);
}

/** Validasi sisi klien yang sama dengan server (pesan berbahasa Indonesia + kode galat). */
export function validate(view: ViewConfig, values: Record<string, unknown>, mode: "create" | "edit", currentId?: string): Record<string, string> {
	const errors: Record<string, string> = {};
	const fields: FieldDef[] = formFields(view, mode).flatMap((s) => s.fields);
	for (const f of fields) {
		if (f.readonly) continue;
		const v = values[f.name];
		const empty = v === null || v === undefined || v === "" || (Array.isArray(v) && v.length === 0);
		if (f.required && empty) {
			errors[f.name] = `${f.label} wajib diisi.`;
			continue;
		}
		if (empty) continue;
		if (f.pattern && !new RegExp(f.pattern).test(String(v))) errors[f.name] = f.patternMessage ?? `${f.label} tidak sesuai format.`;
		if ((f.kind === "number" || f.kind === "decimal" || f.kind === "money") && Number.isNaN(Number(v))) errors[f.name] = `${f.label} harus berupa angka.`;
		if (f.min !== undefined && Number(v) < f.min) errors[f.name] = `${f.label} minimal ${f.min}.`;
		if (f.max !== undefined && Number(v) > f.max) errors[f.name] = `${f.label} maksimal ${f.max}.`;
		if (f.kind === "email" && !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(String(v))) errors[f.name] = "Format e-mail tidak valid.";
		if (f.kind === "date" && f.name === "birth_date" && new Date(String(v)) > new Date()) errors[f.name] = "Tanggal lahir tidak boleh di masa depan.";
		if (f.column?.unique || f.name === "nik") {
			const clash = db.first(view.table, (r) => r.id !== currentId && String(r[f.name] ?? "") === String(v));
			if (clash) errors[f.name] = f.name === "nik" ? "NIK sudah terdaftar di lembaga ini (NIK_ALREADY_USED)." : `${f.label} sudah dipakai.`;
		}
	}
	if (values.marital_status === "KAWIN" && fields.some((f) => f.name === "spouse_name") && !values.spouse_name) errors.spouse_name = "Nama pasangan wajib bila status kawin.";
	for (const [start, end] of [["starts_on", "ends_on"], ["start_date", "end_date"], ["starts_at", "ends_at"], ["opens_on", "closes_on"], ["starts_minute", "ends_minute"]] as const) {
		if (values[start] && values[end] && String(values[end]) < String(values[start]) && typeof values[start] !== "number") errors[end] = "Tanggal selesai harus setelah tanggal mulai.";
		if (typeof values[start] === "number" && typeof values[end] === "number" && Number(values[end]) <= Number(values[start])) errors[end] = "Jam selesai harus setelah jam mulai.";
	}
	return errors;
}

const NUMBERING: Record<string, [string, string]> = {
	mod_invoices: ["invoice_number", "INV/2026/"],
	mod_journals: ["journal_number", "JU/2026/"],
	mod_pos_sales: ["sale_number", "POS/2026/"],
	ppdb_applications: ["registration_number", "PPDB27-"],
};

export function createRow(view: ViewConfig, values: Record<string, unknown>): WriteResult {
	requireFeature(view, "create");
	const errors = validate(view, values, "create");
	if (Object.keys(errors).length) throw new ApiError(422, "VALIDATION_FAILED", "Periksa kembali isian yang ditandai.", { fieldErrors: errors });
	const table = SCHEMA[view.table];
	const row: Record<string, unknown> = {};
	for (const col of table?.columns ?? []) {
		if (col.name === "id" || col.name === "created_at") continue;
		if (col.name in values) row[col.name] = values[col.name];
		else if (col.default !== undefined) {
			const d = col.default.replace(/::\w+$/, "");
			row[col.name] = /^'(.*)'$/.exec(d)?.[1] ?? (/^(true|false)$/i.test(d) ? d.toLowerCase() === "true" : /^-?\d+$/.test(d) ? Number(d) : null);
		} else row[col.name] = null;
	}
	const numbering = NUMBERING[view.table];
	if (numbering) row[numbering[0]] = `${numbering[1]}${String(db.count(view.table) + 1).padStart(5, "0")}`;
	if (view.table === "mod_invoices") row.paid_minor = 0;
	if (view.table === "mod_employees") row.status = "PENDING_SK";
	if (view.table === "mod_expense_claims") row.status = "PENDING";
	Object.assign(row, scopeForNew(view.table));
	const id = db.newId();
	const title = `Tambah ${view.singular}: ${String(row.full_name ?? row.name ?? row.title ?? row.code ?? "").trim()}`.trim();
	const pending = queueChange(view, "create", id, row, title);
	if (pending) return pending;
	if (view.table === "mod_students" || view.table === "mod_employees") {
		const person = db.first("core_persons", (p) => p.nik === values.nik);
		row.person_id = person?.id ?? db.insert("core_persons", { nik: values.nik, full_name: values.full_name, birth_date: values.birth_date, gender: values.gender ?? null }).id;
	}
	const created = db.insert(view.table, { ...row, id });
	audit(view, "CREATED", created);
	return created;
}

export function updateRow(view: ViewConfig, id: string, values: Record<string, unknown>): WriteResult {
	requireFeature(view, "edit");
	const row = getRow(view.table, id);
	requireWritableRow(view.table, row);
	const blocked = view.editBlocked?.(row);
	if (blocked) throw new ApiError(409, "EDIT_NOT_ALLOWED", blocked);
	const errors = validate(view, { ...row, ...values }, "edit", id);
	if (Object.keys(errors).length) throw new ApiError(422, "VALIDATION_FAILED", "Periksa kembali isian yang ditandai.", { fieldErrors: errors });
	const pending = queueChange(view, "edit", id, values, `Ubah ${view.singular}: ${titleOf(view.table, row)}`);
	if (pending) return pending;
	const updated = db.update(view.table, id, values) as Row;
	audit(view, "UPDATED", updated);
	return updated;
}

export function deleteRow(view: ViewConfig, id: string): WriteResult {
	requireFeature(view, "delete");
	const row = getRow(view.table, id);
	requireWritableRow(view.table, row);
	const blocked = view.deleteBlocked?.(row);
	if (blocked) throw new ApiError(409, "DELETE_NOT_ALLOWED", blocked);
	const pending = queueChange(view, "delete", id, {}, `Hapus ${view.singular}: ${titleOf(view.table, row)}`);
	if (pending) return pending;
	db.remove(view.table, id);
	audit(view, "DELETED", row);
	return row;
}

export function archiveRow(view: ViewConfig, id: string, archived: boolean): Row {
	requireFeature(view, "edit");
	const row = getRow(view.table, id);
	requireWritableRow(view.table, row);
	const updated = db.update(view.table, id, { _archived: archived }) as Row;
	audit(view, archived ? "ARCHIVED" : "RESTORED", updated);
	return updated;
}

function audit(view: ViewConfig, action: string, row: Row): void {
	db.insert("core_audit_logs", {
		user_id: db.persona.adminUserId,
		module_code: SCHEMA[view.table]?.module ?? "core",
		action: `${view.table.replace(/^(mod|edu|grd|rpt|pt|cur|lms|cbt|lib|bk|saf|ind|cms|jrn|repo|qa|lppm|pddikti|core|ppdb)_/, "").toUpperCase()}_${action}`,
		entity: view.table,
		entity_id: row.id,
		detail: titleOf(view.table, row),
		ip_address: "10.10.0.15",
	});
}

export function runAction(table: string, id: string, action: RowAction, input: Record<string, unknown>): { row: Row; message: string } {
	if (!demo.can(action.permission)) throw new ApiError(403, "PERMISSION_DENIED", `Aksi "${action.label}" memerlukan izin ${action.permission}.`);
	const row = getRow(table, id);
	const field = statusField(table) ?? "status";
	if (!availableActions(table, row, field).some((a) => a.key === action.key)) {
		throw new ApiError(409, "INVALID_TRANSITION", `Aksi "${action.label}" tidak berlaku untuk status ${enumLabel(row[field])}.`);
	}
	const blocked = action.blocked?.(row);
	if (blocked) throw new ApiError(409, "ACTION_BLOCKED", blocked);
	for (const input_ of action.inputs ?? []) {
		const v = input[input_.name];
		if (input_.required && (v === undefined || v === null || v === "")) throw new ApiError(422, "VALIDATION_FAILED", `${input_.label} wajib diisi.`, { fieldErrors: { [input_.name]: `${input_.label} wajib diisi.` } });
	}
	const patch: Record<string, unknown> = action.run?.(row, input) ?? {};
	if (action.to && patch[field] === undefined) patch[field] = action.to;
	const updated = Object.keys(patch).length ? (db.update(table, id, patch) as Row) : row;
	db.insert("core_audit_logs", { user_id: db.persona.adminUserId, module_code: SCHEMA[table]?.module ?? "core", action: action.key.toUpperCase(), entity: table, entity_id: id, detail: `${action.label}: ${titleOf(table, updated)}`, ip_address: "10.10.0.15" });
	return { row: updated, message: action.success?.(updated) ?? `${action.label} berhasil.` };
}

export function bulkAction(table: string, ids: string[], action: RowAction, input: Record<string, unknown>): BulkResult {
	const result: BulkResult = { ok: [], failed: [] };
	for (const id of ids.slice(0, 500)) {
		const row = db.get(table, id);
		try {
			runAction(table, id, action, input);
			result.ok.push(id);
		} catch (error) {
			result.failed.push({ id, label: titleOf(table, row), reason: error instanceof Error ? error.message : String(error) });
		}
	}
	return result;
}

export interface ImportReport {
	total: number;
	valid: number;
	errors: { row: number; field: string; message: string }[];
	created: number;
	queued: number;
}

export function importRows(view: ViewConfig, records: Record<string, string>[], dryRun: boolean): ImportReport {
	requireFeature(view, "create");
	const report: ImportReport = { total: records.length, valid: 0, errors: [], created: 0, queued: 0 };
	const seen = new Set<string>();
	records.slice(0, 5000).forEach((record, index) => {
		const values: Record<string, unknown> = {};
		for (const [k, v] of Object.entries(record)) values[k] = v === "" ? null : v;
		const errors = validate(view, values, "create");
		const natural = String(values.nik ?? values.code ?? values.sku ?? values.isbn ?? "");
		if (natural && seen.has(natural)) errors._row = `Duplikat di dalam berkas (${natural}).`;
		if (natural) seen.add(natural);
		const entries = Object.entries(errors);
		if (entries.length) for (const [field, message] of entries) report.errors.push({ row: index + 2, field, message });
		else {
			report.valid++;
			if (!dryRun) {
				const result = createRow(view, values);
				if (isPending(result)) report.queued++;
				else report.created++;
			}
		}
	});
	return report;
}

export function toCsv(columns: { name: string; label: string }[], rows: Row[], format: (row: Row, name: string) => string): string {
	const esc = (v: string) => (/[",\n;]/.test(v) ? `"${v.replace(/"/g, '""')}"` : v);
	const lines = [columns.map((c) => esc(c.label)).join(",")];
	for (const row of rows) lines.push(columns.map((c) => esc(format(row, c.name))).join(","));
	return `﻿${lines.join("\n")}`;
}

export function download(filename: string, content: string, type = "text/csv;charset=utf-8"): void {
	const blob = new Blob([content], { type });
	const url = URL.createObjectURL(blob);
	const a = document.createElement("a");
	a.href = url;
	a.download = filename;
	document.body.append(a);
	a.click();
	a.remove();
	setTimeout(() => URL.revokeObjectURL(url), 1000);
}
