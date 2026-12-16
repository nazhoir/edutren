// Alur status dan aksi baris untuk semua entitas (mengikuti docs/modules/<kode>.md bagian 7 dan 10).
// Aksi tanpa `to` tidak mengubah status (mis. isi saldo, balik jurnal, kirim pengingat).
import { isoDate, rupiah } from "../core/format";
import { approvalPolicy } from "../core/customRoles.svelte";
import type { InputKind, Permission, Row } from "../core/types";
import { db } from "./db.svelte";
import { demo } from "../state/demo.svelte";
import { applyEmployeeTransfer, applyPromotion, applyTransfer, ensureFoundationNumber, ensurePerson, enrollAt, nextNumber, receivePurchase, shiftTotals } from "./domain";
import { SCHEMA } from "./schema";
import { pesantrenPredicate, ptLetter } from "./seed/helpers";
import { titleOf } from "./titles";
import { unitInfo } from "./units";

export interface ActionInput {
	name: string;
	label: string;
	kind: InputKind;
	required?: boolean;
	options?: { value: string; label: string }[];
	ref?: string;
	placeholder?: string;
	hint?: string;
	initial?: (row: Row) => unknown;
	min?: number;
	max?: number;
}

export interface RowAction {
	key: string;
	label: string;
	permission: Permission;
	/** Status asal yang mengizinkan aksi ('*' = semua). */
	from?: string[];
	/** Status tujuan; kosong = aksi tanpa perubahan status. */
	to?: string;
	tone?: "primary" | "danger" | "neutral";
	confirm?: string;
	inputs?: ActionInput[];
	/** Tampilkan aksi hanya bila bernilai true (selain cek `from`). */
	when?: (row: Row) => boolean;
	/** Alasan aksi dinonaktifkan (tombol tetap terlihat). */
	blocked?: (row: Row) => string | null;
	/** Efek tambahan: kembalikan patch untuk baris ini. */
	run?: (row: Row, input: Record<string, unknown>) => Record<string, unknown> | undefined;
	/** Pesan sukses. */
	success?: (row: Row) => string;
	bulk?: boolean;
}

export const STATUS_FIELD: Record<string, string> = {
	pt_theses: "stage",
	mod_applicants: "stage",
	edu_promotion_items: "decision",
};

const now = (): string => new Date().toISOString();
/** Nomor induk yang baru terbit per aksi (untuk pesan sukses). */
const enrolled = new Map<string, string>();
/** Pesan hasil aksi yang dihitung di `run` (ditampilkan oleh `success`). */
const applied = new Map<string, string>();

function promotionOpen(row: Row, kind: string): boolean {
	const batch = db.get("edu_promotion_batches", row.batch_id);
	return batch?.kind === kind && batch?.status === "DRAFT";
}

/** Isi kolom gabung templat surat ({{nama}}, …); kolom yang tidak dikenal ditandai "…". */
export function mergeLetter(body: string, values: Record<string, string>): string {
	return body.replace(/\{\{([a-z_]+)\}\}/g, (_m, key: string) => values[key] ?? "…");
}
const today = (): string => isoDate(new Date());

function tr(key: string, label: string, from: string[], to: string, permission: Permission, opts: Partial<RowAction> = {}): RowAction {
	return { key, label, from, to, permission, tone: "primary", ...opts };
}

const reason = (label = "Alasan", required = true): ActionInput => ({ name: "reason", label, kind: "textarea", required });
const note = (label = "Catatan", required = false): ActionInput => ({ name: "note", label, kind: "textarea", required });

function audit(module: string, action: string, entity: string, entityId: string, detail?: string): void {
	db.insert("core_audit_logs", { user_id: db.persona.adminUserId, module_code: module, action, entity, entity_id: entityId, detail: detail ?? null, ip_address: "10.10.0.15" });
}

/** Tabel entitas asal per modul untuk kotak persetujuan. */
export const APPROVAL_ENTITY: Record<string, string> = { expenses: "mod_expense_claims", time_off: "mod_leave_requests", employees: "mod_employees", invoicing: "mod_invoices", students: "mod_students" };

/** Notifikasi ke satu peran admin (mis. Kepala Sekolah) — `role_code` menyaring tampilan. */
export function notifyRole(roleCode: string, title: string, link: string, body?: string): Row {
	return db.insert("core_notifications", { audience: "admin", kind: "ACTION", title, body: body ?? null, link, role_code: roleCode, read_at: null });
}

/** Ajukan persetujuan berjenjang untuk tindakan staf; notifikasi ke penyetuju langkah pertama. */
export function enqueueApproval(opts: { moduleCode: string; entityId: string; stage: string; categoryCode: string; scopeId: string; title: string; link: string; requesterRole: string }): Row | null {
	const category = db.first("mod_approval_categories", (c) => c.code === opts.categoryCode && c.scope_id === opts.scopeId) ?? db.first("mod_approval_categories", (c) => c.code === opts.categoryCode);
	if (!category) return null;
	const requester = db.first("core_users", (u) => u.role_code === opts.requesterRole && u.status === "ACTIVE") ?? db.get("core_users", db.persona.adminUserId);
	const request = db.insert("mod_approval_requests", { scope_type: "INSTITUTION", scope_id: opts.scopeId, module_code: opts.moduleCode, entity_id: opts.entityId, stage: opts.stage, status: "PENDING", requester_id: requester?.id ?? null, decided_by: null, decided_at: null, category_id: category.id, current_step: 1 });
	const step = db.first("mod_approval_steps", (s) => s.category_id === category.id && Number(s.step_order) === 1);
	notifyRole(String(step?.approver_role ?? "PRINCIPAL"), opts.title, opts.link, `Diajukan oleh ${String(requester?.display_name ?? "staf")}.`);
	return request;
}

/** Terapkan perubahan CRUD yang sudah lolos seluruh langkah persetujuan. */
function applyCrudEffect(request: Row, decision: "APPROVED" | "REJECTED"): string | null {
	const label = String(request.title ?? "Perubahan data");
	if (decision !== "APPROVED") {
		const requester = db.get("core_users", request.requester_id);
		notifyRole(String(requester?.role_code ?? "STAFF"), `${label} ditolak`, "/demo/admin/modules/approvals/kotak-masuk", String(request.decision_note ?? "Perubahan tidak diterapkan."));
		return `${label} ditolak; data tidak diubah.`;
	}
	const payload = request.payload as { table?: string; values?: Record<string, unknown> } | null;
	const table = String(payload?.table ?? "");
	const values = payload?.values ?? {};
	if (!table) return null;
	const id = String(request.entity_id);
	if (request.action === "create") {
		if (table === "mod_students" || table === "mod_employees") {
			const person = db.first("core_persons", (p) => p.nik === values.nik);
			values.person_id = person?.id ?? db.insert("core_persons", { nik: values.nik, full_name: values.full_name, birth_date: values.birth_date, gender: values.gender ?? null }).id;
		}
		db.insert(table, { ...values, id });
		return `${label} disetujui; data baru tersimpan.`;
	}
	if (request.action === "edit") {
		db.update(table, id, values);
		return `${label} disetujui dan diterapkan.`;
	}
	if (request.action === "delete") {
		db.remove(table, id);
		return `${label} disetujui; data dihapus.`;
	}
	return null;
}

/** Efek keputusan persetujuan ke modul asal (outbox WP-2.1). */
export function applyApprovalEffect(request: Row, decision: "APPROVED" | "REJECTED"): string | null {
	if (request.feature_key) return applyCrudEffect(request, decision);
	const entityId = String(request.entity_id);
	switch (request.module_code) {
		case "expenses":
			db.update("mod_expense_claims", entityId, { status: decision });
			return decision === "APPROVED" ? "Klaim biaya disetujui dan siap dibayar." : "Klaim biaya ditolak.";
		case "time_off": {
			db.update("mod_leave_requests", entityId, { status: decision, decided_by: db.persona.adminUserId });
			const req = db.get("mod_leave_requests", entityId);
			if (decision === "APPROVED" && req) db.insert("mod_substitute_triggers", { leave_request_id: req.id, employee_id: req.employee_id, start_date: req.start_date, end_date: req.end_date, status: "OPEN" });
			return decision === "APPROVED" ? "Cuti disetujui; presensi CUTI ditulis dan pemicu guru pengganti dibuat." : "Cuti ditolak.";
		}
		case "employees":
			db.update("mod_employees", entityId, { status: decision === "APPROVED" ? "ACTIVE" : "REJECTED_SK", sk_issued_at: decision === "APPROVED" ? now() : null });
			return decision === "APPROVED" ? "SK terbit; pegawai aktif." : "Pengajuan SK ditolak.";
		case "invoicing": {
			const adj = db.first("mod_invoice_adjustments", (a) => a.approval_id === request.id);
			if (adj) {
				db.update("mod_invoice_adjustments", adj.id, { status: decision === "APPROVED" ? "APPLIED" : "REJECTED", applied_at: decision === "APPROVED" ? now() : null });
				if (decision === "APPROVED") {
					const inv = db.get("mod_invoices", adj.invoice_id);
					if (inv && adj.kind === "VOID") db.update("mod_invoices", inv.id, { status: "VOID", voided_at: now(), void_reason: adj.reason });
					if (inv && adj.kind === "CREDIT_NOTE") {
						const paid = Math.max(0, Number(inv.paid_minor) - Number(adj.amount_minor ?? 0));
						db.update("mod_invoices", inv.id, { paid_minor: paid, status: paid === 0 ? "CREDITED" : "PARTIAL" });
					}
				}
			}
			return decision === "APPROVED" ? "Penyesuaian tagihan diterapkan." : "Penyesuaian tagihan ditolak.";
		}
		case "students": {
			const student = db.get("mod_students", entityId);
			const name = String(student?.full_name ?? "Peserta didik");
			if (decision === "APPROVED" && student) db.update("mod_students", student.id, { enrollment_verified_at: now(), enrollment_verified_by: db.persona.adminUserId });
			const requester = db.get("core_users", request.requester_id);
			notifyRole(String(requester?.role_code ?? "STAFF"), decision === "APPROVED" ? `Pendaftaran ${name} disetujui` : `Pendaftaran ${name} dikembalikan`, "/demo/admin/modules/students/siswa", decision === "APPROVED" ? "Data peserta didik telah diverifikasi Kepala Sekolah." : "Perbaiki data lalu ajukan ulang.");
			return decision === "APPROVED" ? "Pendaftaran peserta didik diverifikasi Kepala Sekolah." : "Pendaftaran dikembalikan ke Tata Usaha.";
		}
		default:
			return null;
	}
}

/** Peran penyetuju berurutan: kebijakan fitur (CRUD) atau langkah kategori (modul asal). */
export function approvalStepRoles(request: Row): string[] {
	if (request.feature_key) return approvalPolicy(String(request.feature_key))?.steps ?? [];
	return db
		.where("mod_approval_steps", (s) => s.category_id === request.category_id)
		.sort((a, b) => Number(a.step_order) - Number(b.step_order))
		.map((s) => String(s.approver_role));
}

function stepsFor(request: Row): number {
	return approvalStepRoles(request).length || 1;
}

/** Hanya penyetuju giliran sekarang yang boleh memutuskan (kebijakan berjenjang). */
export function canDecide(request: Row): boolean {
	const roles = approvalStepRoles(request);
	return roles.length === 0 || roles[Number(request.current_step ?? 1) - 1] === demo.roleFor();
}

export const ACTIONS: Record<string, RowAction[]> = {
	// ------------------------------------------------------------ peserta didik
	mod_students: [
		tr("leave", "Cutikan", ["ACTIVE"], "ON_LEAVE", "ACADEMIC_WRITE", { tone: "neutral", inputs: [{ name: "effective_on", label: "Tanggal berlaku", kind: "date", required: true }, reason()] }),
		tr("reactivate", "Aktifkan kembali", ["ON_LEAVE"], "ACTIVE", "ACADEMIC_WRITE"),
		tr("graduate", "Luluskan", ["ACTIVE"], "GRADUATED", "ACADEMIC_WRITE", { bulk: true, confirm: "Status lulus bersifat final. Lanjutkan?" }),
		tr("transfer", "Mutasi keluar", ["ACTIVE"], "TRANSFERRED_OUT", "ACADEMIC_WRITE", {
			tone: "danger",
			inputs: [{ name: "destination", label: "Sekolah tujuan", kind: "text", required: true }, reason("Alasan mutasi")],
			run: (r, i) => {
				db.insert("stu_transfers", { scope_type: "INSTITUTION", scope_id: r.scope_id, transfer_number: nextNumber(String(r.scope_id), "TRANSFER", {}), student_id: r.id, kind: "OUT", from_unit_id: r.scope_id, to_unit_id: null, to_group_id: null, school_name: i.destination, reason: i.reason, effective_on: today(), new_member_number: null, document_key: null, status: "DONE" });
				return undefined;
			},
			success: (r) => `${String(r.full_name)} tercatat mutasi keluar; riwayat ada di menu Daftar mutasi.`,
		}),
		{ key: "issue_niy", label: "Terbitkan NIY", permission: "ACADEMIC_WRITE", tone: "neutral", when: (r) => !db.get("core_persons", r.person_id)?.foundation_number, run: (r) => (ensureFoundationNumber(r.person_id), undefined), success: (r) => `NIY ${String(db.get("core_persons", r.person_id)?.foundation_number ?? "")} diterbitkan.` },
		tr("dropout", "Keluarkan", ["ACTIVE", "ON_LEAVE"], "DROPPED_OUT", "ACADEMIC_WRITE", { tone: "danger", inputs: [reason()], confirm: "Peserta didik yang dikeluarkan tidak dapat diaktifkan kembali." }),
	],
	ppdb_waves: [
		tr("open", "Buka pendaftaran", ["DRAFT"], "OPEN", "ACADEMIC_WRITE"),
		tr("close", "Tutup pendaftaran", ["OPEN"], "CLOSED", "ACADEMIC_WRITE", { tone: "neutral" }),
	],
	ppdb_applications: [
		tr("verify", "Verifikasi berkas", ["SUBMITTED"], "VERIFIED", "ACADEMIC_WRITE", { bulk: true }),
		tr("score", "Input nilai tes", ["VERIFIED"], "TESTED", "ACADEMIC_WRITE", { inputs: [{ name: "test_score", label: "Nilai tes", kind: "decimal", required: true, min: 0, max: 100 }], run: (_r, i) => ({ test_score: Number(i.test_score) }) }),
		tr("accept", "Terima", ["TESTED"], "ACCEPTED", "ACADEMIC_WRITE", { bulk: true }),
		tr("reject", "Tolak", ["SUBMITTED", "VERIFIED", "TESTED"], "REJECTED", "ACADEMIC_WRITE", { tone: "danger", inputs: [reason()], run: (_r, i) => ({ note: i.reason }) }),
		tr("enroll", "Daftar ulang", ["ACCEPTED"], "ENROLLED", "ACADEMIC_WRITE", {
			run: (r) => {
				const person = ensurePerson(r);
				const unit = String(r.scope_id ?? "unit-sma");
				const category = unitInfo(unit)?.category;
				const row = enrollAt(unit, { ...r, person_id: person.id } as Row, null, { grade: category === "HIGHER_ED" ? "Semester 1" : unit === "unit-smp" ? "VII" : "X", study_program_id: r.study_program_id ?? null, entry_year: category === "HIGHER_ED" ? new Date().getFullYear() : null });
				enrolled.set(r.id, String(row.nis));
				return undefined;
			},
			success: (r) => `${String(r.full_name)} terdaftar dengan ${unitInfo(String(r.scope_id))?.category === "HIGHER_ED" ? "NIM" : "nomor induk"} ${enrolled.get(r.id) ?? "baru"}; NIY yayasan terbit otomatis.`,
		}),
	],
	// ------------------------------------------------------------ pegawai
	mod_employees: [
		tr("issue_sk", "Terbitkan SK", ["PENDING_SK"], "ACTIVE", "APPROVE", { run: () => ({ sk_issued_at: now() }) }),
		tr("reject_sk", "Tolak SK", ["PENDING_SK"], "REJECTED_SK", "APPROVE", { tone: "danger", inputs: [reason()] }),
		tr("resubmit_sk", "Ajukan ulang SK", ["REJECTED_SK"], "PENDING_SK", "HR_WRITE"),
		tr("deactivate", "Nonaktifkan", ["ACTIVE"], "INACTIVE", "HR_WRITE", { tone: "neutral", inputs: [reason()] }),
		tr("reactivate", "Aktifkan kembali", ["INACTIVE"], "ACTIVE", "HR_WRITE"),
		tr("retire", "Pensiunkan", ["ACTIVE"], "RETIRED", "HR_WRITE", { tone: "neutral", inputs: [{ name: "effective_on", label: "TMT pensiun", kind: "date", required: true }] }),
		tr("terminate", "Berhentikan", ["ACTIVE", "INACTIVE"], "TERMINATED", "HR_WRITE", { tone: "danger", inputs: [reason()], confirm: "Akun pengguna pegawai ini ikut dinonaktifkan." }),
	],
	// ------------------------------------------------------------ persetujuan
	mod_approval_requests: [
		{
			key: "approve",
			label: "Setujui",
			permission: "APPROVE",
			from: ["PENDING"],
			tone: "primary",
			when: canDecide,
			inputs: [note("Catatan keputusan")],
			run: (r, i) => {
				const total = stepsFor(r);
				const step = Number(r.current_step ?? 1);
				if (step < total) {
					const nextRole = approvalStepRoles(r)[step];
					if (nextRole) notifyRole(nextRole, String(r.title ?? r.stage), "/demo/admin/modules/approvals/kotak-masuk", `Langkah ${step} disetujui; menunggu keputusan Anda.`);
					return { current_step: step + 1, decision_note: i.note ?? null };
				}
				applyApprovalEffect(r, "APPROVED");
				return { status: "APPROVED", decided_by: db.persona.adminUserId, decided_at: now(), decision_note: i.note ?? "Disetujui." };
			},
			success: (r) => (r.status === "APPROVED" ? "Permintaan disetujui di langkah terakhir; efek diterapkan ke modul asal." : `Disetujui; lanjut ke langkah ${String(r.current_step)}.`),
			bulk: true,
		},
		tr("reject", "Tolak", ["PENDING"], "REJECTED", "APPROVE", {
			tone: "danger",
			when: canDecide,
			inputs: [reason("Alasan penolakan")],
			run: (r, i) => {
				applyApprovalEffect(r, "REJECTED");
				return { decided_by: db.persona.adminUserId, decided_at: now(), decision_note: i.reason };
			},
		}),
		tr("revise", "Minta revisi", ["PENDING"], "REVISION_REQUESTED", "APPROVE", { tone: "neutral", when: canDecide, inputs: [note("Yang perlu diperbaiki", true)], run: (_r, i) => ({ current_step: 1, decision_note: i.note }) }),
		tr("resubmit", "Kirim ulang", ["REVISION_REQUESTED"], "PENDING", "SELF_SERVICE", { run: () => ({ current_step: 1, decision_note: null }) }),
		tr("cancel", "Batalkan", ["PENDING", "REVISION_REQUESTED"], "CANCELLED", "SELF_SERVICE", { tone: "danger", confirm: "Permintaan yang dibatalkan tidak dapat diaktifkan lagi." }),
	],
	// ------------------------------------------------------------ tagihan
	mod_invoices: [
		{
			key: "pay",
			label: "Catat pembayaran",
			permission: "FINANCE_WRITE",
			from: ["UNPAID", "PARTIAL"],
			tone: "primary",
			inputs: [
				{ name: "amount_minor", label: "Nominal", kind: "money", required: true, initial: (r) => Number(r.total_minor) - Number(r.paid_minor) },
				{ name: "channel", label: "Kanal", kind: "select", required: true, options: [{ value: "CASH", label: "Tunai" }, { value: "VA", label: "Virtual account" }, { value: "QRIS", label: "QRIS" }, { value: "WALLET", label: "Dompet" }], initial: () => "CASH" },
				{ name: "reference", label: "Referensi", kind: "text", placeholder: "Nomor VA / bukti transfer" },
			],
			blocked: (r) => (r.status === "VOID" ? "Tagihan void tidak dapat dibayar." : null),
			run: (r, i) => {
				const remaining = Number(r.total_minor) - Number(r.paid_minor);
				const amount = Math.min(Number(i.amount_minor), remaining);
				if (!(amount > 0)) throw new Error("PAYMENT_AMOUNT_INVALID|Nominal harus lebih dari 0 dan tidak melebihi sisa tagihan.");
				db.insert("mod_invoice_payments", { invoice_id: r.id, amount_minor: amount, channel: i.channel, reference: i.reference ?? null, idempotency_key: db.newId(), paid_by_user_id: db.persona.adminUserId, paid_at: now() });
				const paid = Number(r.paid_minor) + amount;
				audit("invoicing", "PAYMENT_RECORDED", "mod_invoices", r.id, `Pembayaran ${rupiah(amount)}`);
				return { paid_minor: paid, status: paid >= Number(r.total_minor) ? "PAID" : "PARTIAL", channel: i.channel };
			},
			success: (r) => (r.status === "PAID" ? "Pembayaran tercatat; tagihan lunas." : `Pembayaran tercatat; sisa ${rupiah(Number(r.total_minor) - Number(r.paid_minor))}.`),
		},
		{
			key: "remind",
			label: "Kirim pengingat",
			permission: "FINANCE_WRITE",
			from: ["UNPAID", "PARTIAL"],
			tone: "neutral",
			bulk: true,
			success: () => "Pengingat dikirim ke wali lewat notifikasi aplikasi.",
		},
		{
			key: "void",
			label: "Ajukan void",
			permission: "FINANCE_WRITE",
			from: ["UNPAID"],
			tone: "danger",
			inputs: [reason("Alasan void")],
			blocked: (r) => (db.first("mod_invoice_adjustments", (a) => a.invoice_id === r.id && a.status === "PENDING") ? "Masih ada penyesuaian menunggu persetujuan." : null),
			run: (r, i) => {
				const req = db.insert("mod_approval_requests", { module_code: "invoicing", entity_id: r.id, stage: "INVOICE_ADJUSTMENT", status: "PENDING", requester_id: db.persona.adminUserId, current_step: 1, category_id: db.first("mod_approval_categories", (c) => c.code === "INVOICE_ADJUSTMENT")?.id ?? null });
				db.insert("mod_invoice_adjustments", { invoice_id: r.id, kind: "VOID", amount_minor: null, reason: i.reason, approval_id: req.id, requested_by_user_id: db.persona.adminUserId, status: "PENDING" });
				return undefined;
			},
			success: () => "Void diajukan; menunggu persetujuan kepala sekolah.",
		},
		{
			key: "credit",
			label: "Ajukan credit note",
			permission: "FINANCE_WRITE",
			from: ["PAID", "PARTIAL"],
			tone: "neutral",
			inputs: [{ name: "amount_minor", label: "Nominal dikembalikan", kind: "money", required: true }, reason()],
			run: (r, i) => {
				if (Number(i.amount_minor) > Number(r.paid_minor)) throw new Error("CREDIT_EXCEEDS_PAID|Credit note melebihi jumlah yang sudah dibayar.");
				const req = db.insert("mod_approval_requests", { module_code: "invoicing", entity_id: r.id, stage: "INVOICE_ADJUSTMENT", status: "PENDING", requester_id: db.persona.adminUserId, current_step: 1, category_id: db.first("mod_approval_categories", (c) => c.code === "INVOICE_ADJUSTMENT")?.id ?? null });
				db.insert("mod_invoice_adjustments", { invoice_id: r.id, kind: "CREDIT_NOTE", amount_minor: Number(i.amount_minor), reason: i.reason, approval_id: req.id, requested_by_user_id: db.persona.adminUserId, status: "PENDING" });
				return undefined;
			},
			success: () => "Credit note diajukan; menunggu persetujuan.",
		},
	],
	// ------------------------------------------------------------ akuntansi
	mod_journals: [
		tr("post", "Posting", ["DRAFT"], "POSTED", "FINANCE_WRITE", {
			bulk: true,
			blocked: (r) => {
				const lines = db.where("mod_journal_lines", (l) => l.journal_id === r.id);
				const debit = lines.reduce((s, l) => s + Number(l.debit_minor), 0);
				const credit = lines.reduce((s, l) => s + Number(l.credit_minor), 0);
				return debit !== credit ? "Debit dan kredit belum seimbang." : lines.length < 2 ? "Jurnal minimal dua baris." : null;
			},
		}),
		{
			key: "reverse",
			label: "Balik jurnal",
			permission: "FINANCE_WRITE",
			from: ["POSTED"],
			tone: "neutral",
			inputs: [reason("Alasan pembalikan")],
			blocked: (r) => (r.reversed_by_journal_id ? "Jurnal ini sudah dibalik." : r.reverses_journal_id ? "Jurnal pembalik tidak dapat dibalik lagi." : null),
			run: (r, i) => {
				const rev = db.insert("mod_journals", { journal_number: `JU/2026/${String(db.count("mod_journals") + 1).padStart(4, "0")}`, description: `Pembalikan ${String(r.journal_number)}: ${String(i.reason)}`, status: "POSTED", reverses_journal_id: r.id, reversed_by_journal_id: null, journal_date: today() });
				for (const line of db.where("mod_journal_lines", (l) => l.journal_id === r.id)) db.insert("mod_journal_lines", { journal_id: rev.id, account_id: line.account_id, debit_minor: line.credit_minor, credit_minor: line.debit_minor });
				return { reversed_by_journal_id: rev.id };
			},
			success: () => "Jurnal pembalik dibuat dan diposting.",
		},
	],
	mod_expense_claims: [
		tr("pay", "Tandai dibayar", ["APPROVED"], "PAID", "FINANCE_WRITE", { bulk: true }),
		{ key: "payroll", label: "Ganti lewat gaji", permission: "FINANCE_WRITE", from: ["APPROVED"], to: "REIMBURSED_IN_PAYROLL", tone: "neutral", success: () => "Klaim akan dibayarkan pada slip gaji periode berjalan." },
	],
	// ------------------------------------------------------------ dompet
	mod_wallets: [
		{
			key: "topup",
			label: "Isi saldo",
			permission: "FINANCE_WRITE",
			from: ["ACTIVE"],
			inputs: [{ name: "amount_minor", label: "Nominal", kind: "money", required: true }, { name: "reference", label: "Keterangan", kind: "text", placeholder: "Top-up loket TU" }],
			run: (r, i) => {
				const amount = Number(i.amount_minor);
				if (!(amount > 0)) throw new Error("INVALID_AMOUNT|Nominal harus lebih dari 0.");
				db.insert("mod_wallet_transactions", { wallet_id: r.id, tx_type: "TOPUP", amount_minor: amount, reference: i.reference || "Top-up loket", actor_user_id: db.persona.adminUserId });
				return { balance_minor: Number(r.balance_minor) + amount };
			},
			success: (r) => `Saldo kini ${rupiah(r.balance_minor)}.`,
		},
		{
			key: "limit",
			label: "Atur batas harian",
			permission: "FINANCE_WRITE",
			tone: "neutral",
			inputs: [{ name: "daily_limit_minor", label: "Batas harian", kind: "money", required: true, initial: (r) => r.daily_limit_minor }],
			run: (_r, i) => ({ daily_limit_minor: Number(i.daily_limit_minor) }),
		},
		{
			key: "unlock_pin",
			label: "Buka kunci PIN",
			permission: "FINANCE_WRITE",
			tone: "neutral",
			when: (r) => Number(r.pin_failed_count) >= 3 || !!r.pin_locked_until,
			run: () => ({ pin_failed_count: 0, pin_locked_until: null }),
		},
		tr("freeze", "Bekukan", ["ACTIVE"], "FROZEN", "FINANCE_WRITE", { tone: "danger", inputs: [reason()] }),
		tr("unfreeze", "Aktifkan", ["FROZEN"], "ACTIVE", "FINANCE_WRITE"),
	],
	mod_savings_withdrawals: [
		tr("approve", "Setujui", ["PENDING"], "APPROVED", "FINANCE_WRITE", { bulk: true }),
		tr("reject", "Tolak", ["PENDING"], "REJECTED", "FINANCE_WRITE", { tone: "danger", inputs: [reason()] }),
	],
	mod_wallet_mandates: [
		{ key: "revoke", label: "Cabut mandat", permission: "FINANCE_WRITE", tone: "danger", when: (r) => !!r.active && !r.revoked_at, confirm: "Auto-debit berhenti untuk tagihan berikutnya.", run: () => ({ active: false, revoked_at: now() }) },
	],
	// ------------------------------------------------------------ aset & persediaan & kasir
	mod_assets: [
		tr("damage", "Laporkan rusak", ["IN_USE"], "DAMAGED", "FINANCE_WRITE", {
			tone: "neutral",
			inputs: [note("Kerusakan", true)],
			run: (r, i) => {
				db.insert("mod_asset_tickets", { asset_id: r.id, note: i.note, status: "OPEN" });
				return undefined;
			},
			success: () => "Aset ditandai rusak dan tiket pemeliharaan dibuka.",
		}),
		tr("repair", "Tandai diperbaiki", ["DAMAGED"], "IN_USE", "FINANCE_WRITE"),
		tr("dispose", "Hapuskan", ["IN_USE", "DAMAGED"], "DISPOSED", "FINANCE_WRITE", { tone: "danger", inputs: [reason("Dasar penghapusan (BA)")], confirm: "Aset yang dihapuskan tidak dapat dipinjam lagi." }),
	],
	mod_asset_tickets: [
		tr("process", "Proses", ["OPEN"], "IN_PROGRESS", "FINANCE_WRITE"),
		tr("close", "Tutup tiket", ["IN_PROGRESS"], "CLOSED", "FINANCE_WRITE", { inputs: [note("Hasil perbaikan")] }),
	],
	mod_asset_loans: [tr("return", "Catat kembali", ["LOANED", "OVERDUE"], "RETURNED", "FINANCE_WRITE", { run: () => ({ returned_at: now() }), bulk: true })],
	mod_inventory_stock: [
		{
			key: "adjust",
			label: "Sesuaikan stok",
			permission: "FINANCE_WRITE",
			inputs: [{ name: "quantity", label: "Jumlah baru", kind: "number", required: true, min: 0, initial: (r) => r.quantity }, reason("Alasan penyesuaian")],
			run: (_r, i) => {
				if (Number(i.quantity) < 0) throw new Error("STOCK_NEGATIVE|Stok tidak boleh negatif.");
				return { quantity: Number(i.quantity) };
			},
		},
	],
	mod_pos_sales: [tr("void", "Batalkan transaksi", ["COMPLETED"], "VOIDED", "STORE_MANAGE", { tone: "danger", inputs: [reason()], confirm: "Stok dikembalikan dan dana dibalik ke metode bayar asal." })],
	// ------------------------------------------------------------ SDM
	mod_payroll_runs: [tr("post", "Posting periode", ["DRAFT"], "POSTED", "FINANCE_WRITE", { confirm: "Setelah diposting, slip gaji terkunci dan dapat dilihat pegawai.", blocked: (r) => (db.count("mod_payslips", (p) => p.run_id === r.id) === 0 ? "Belum ada slip pada periode ini." : null) })],
	mod_appraisal_cycles: [tr("close", "Tutup siklus", ["OPEN"], "CLOSED", "HR_WRITE", { tone: "neutral", blocked: (r) => (db.count("mod_appraisals", (a) => a.cycle_id === r.id && a.status !== "FINAL") > 0 ? "Masih ada penilaian yang belum final." : null) })],
	mod_appraisals: [
		tr("submit", "Ajukan", ["DRAFT"], "SUBMITTED", "SELF_SERVICE"),
		tr("finalize", "Finalkan", ["SUBMITTED"], "FINAL", "HR_WRITE", { bulk: true }),
		tr("return", "Kembalikan", ["SUBMITTED"], "DRAFT", "HR_WRITE", { tone: "neutral", inputs: [note("Catatan perbaikan", true)] }),
	],
	mod_applicants: [
		tr("screen", "Lolos berkas", ["APPLIED"], "SCREENING", "HR_WRITE", { bulk: true }),
		tr("interview", "Undang wawancara", ["SCREENING"], "INTERVIEW", "HR_WRITE", { inputs: [{ name: "at", label: "Jadwal wawancara", kind: "datetime", required: true }] }),
		tr("offer", "Beri penawaran", ["INTERVIEW"], "OFFER", "HR_WRITE"),
		tr("hire", "Konversi ke pegawai", ["OFFER"], "HIRED", "HR_WRITE", {
			blocked: (r) => (!r.birth_place || !r.gender || !r.marital_status || !r.nik ? "Lengkapi NIK, tempat lahir, jenis kelamin, dan status perkawinan." : null),
			run: (r) => {
				const emp = db.insert("mod_employees", { nik: r.nik, full_name: r.full_name, birth_date: r.birth_date, birth_place: r.birth_place, gender: r.gender, marital_status: r.marital_status, position: r.position, status: "PENDING_SK", education: r.highest_education });
				return { converted_employee_id: emp.id };
			},
			success: () => "Pelamar dikonversi menjadi pegawai (menunggu SK).",
		}),
		tr("reject", "Tolak", ["APPLIED", "SCREENING", "INTERVIEW", "OFFER"], "REJECTED", "HR_WRITE", { tone: "danger", inputs: [reason()], bulk: true }),
	],
	mod_leave_requests: [
		tr("approve", "Setujui", ["PENDING"], "APPROVED", "APPROVE", { run: () => ({ decided_by: db.persona.adminUserId }), bulk: true }),
		tr("reject", "Tolak", ["PENDING"], "REJECTED", "APPROVE", { tone: "danger", inputs: [reason()], run: () => ({ decided_by: db.persona.adminUserId }) }),
	],
	mod_substitute_triggers: [
		tr("assign", "Tetapkan pengganti", ["OPEN"], "ASSIGNED", "ACADEMIC_WRITE", { inputs: [{ name: "substitute", label: "Guru pengganti", kind: "entity", ref: "mod_employees", required: true }] }),
		tr("close", "Selesai", ["ASSIGNED"], "CLOSED", "ACADEMIC_WRITE", { tone: "neutral" }),
	],
	// ------------------------------------------------------------ tata kelola
	mod_id_cards: [
		tr("revoke", "Cabut kartu", ["ACTIVE"], "REVOKED", "HR_WRITE", { tone: "danger", inputs: [reason()], bulk: true }),
		{
			key: "reissue",
			label: "Cetak ulang (versi baru)",
			permission: "HR_WRITE",
			from: ["ACTIVE", "REVOKED", "EXPIRED"],
			tone: "neutral",
			run: (r) => {
				db.insert("mod_id_cards", { ...r, id: undefined, status: "ACTIVE", card_version: Number(r.card_version) + 1, issued_at: now(), valid_until: "2027-12-31" });
				return { status: "REVOKED" };
			},
			success: () => "Kartu versi baru diterbitkan; versi lama dicabut.",
		},
	],
	mod_letters: [
		tr("submit", "Ajukan", ["DRAFT"], "PENDING", "LETTER_PROCESS"),
		tr("approve", "Setujui", ["PENDING"], "APPROVED", "APPROVE", { bulk: true, run: (r) => (String(r.letter_number ?? "").startsWith("DRAF") ? { letter_number: nextNumber(String(r.scope_id), "LETTER", { classification: String(r.classification_code ?? "PP.03") }) } : undefined) }),
		tr("return", "Kembalikan", ["PENDING"], "DRAFT", "APPROVE", { tone: "neutral", inputs: [note("Catatan", true)] }),
		tr("sign", "Tandatangani", ["APPROVED"], "SIGNED", "APPROVE", {
			run: (r) => {
				const doc = db.insert("mod_sign_documents", { title: r.title, sha256_hex: "c0ffee".padEnd(64, "0"), verification_url: "https://alhikmah.sch.id/verify/baru", signed_by: db.persona.adminUserId, signed_at: now(), status: "SEALED" });
				return { sign_document_id: doc.id };
			},
			success: () => "Surat ditandatangani dan disegel SHA-256; QR verifikasi tersedia.",
		}),
		tr("revoke", "Cabut", ["SIGNED"], "REVOKED", "APPROVE", { tone: "danger", inputs: [reason()] }),
	],
	mod_sign_documents: [tr("revoke", "Cabut dokumen", ["SEALED"], "REVOKED", "LETTER_PROCESS", { tone: "danger", inputs: [reason("Catatan pencabutan")], run: (_r, i) => ({ revoked_at: now(), revoked_by: db.persona.adminUserId, revocation_note: i.reason }), confirm: "Verifikasi publik akan menampilkan dokumen ini sebagai DICABUT." })],
	// ------------------------------------------------------------ web
	cms_websites: [
		tr("live", "Tayangkan", ["DRAFT"], "LIVE", "CONTENT_PUBLISH", { blocked: (r) => (db.count("cms_pages", (p) => p.website_id === r.id && p.status === "PUBLISHED") === 0 ? "Terbitkan minimal satu halaman lebih dulu." : null) }),
		tr("offline", "Hentikan tayang", ["LIVE"], "DRAFT", "CONTENT_PUBLISH", { tone: "neutral" }),
		{ key: "ssl", label: "Periksa SSL", permission: "CONTENT_PUBLISH", tone: "neutral", when: (r) => r.ssl_status !== "ACTIVE", run: (r) => ({ ssl_status: r.custom_domain ? "ACTIVE" : "FAILED" }), success: (r) => (r.ssl_status === "ACTIVE" ? "Sertifikat TLS aktif." : "DNS belum mengarah ke server; SSL gagal.") },
	],
	cms_pages: [
		tr("publish", "Terbitkan", ["DRAFT"], "PUBLISHED", "CONTENT_PUBLISH", { run: () => ({ published_at: now() }), bulk: true }),
		tr("unpublish", "Tarik ke draf", ["PUBLISHED"], "DRAFT", "CONTENT_PUBLISH", { tone: "neutral" }),
	],
	cms_blog_posts: [
		tr("publish", "Terbitkan", ["DRAFT"], "PUBLISHED", "CONTENT_PUBLISH", { run: () => ({ published_at: now() }), bulk: true }),
		tr("unpublish", "Tarik ke draf", ["PUBLISHED"], "DRAFT", "CONTENT_PUBLISH", { tone: "neutral" }),
		tr("archive", "Arsipkan", ["PUBLISHED"], "ARCHIVED", "CONTENT_PUBLISH", { tone: "neutral", bulk: true }),
		tr("restore", "Pulihkan ke draf", ["ARCHIVED"], "DRAFT", "CONTENT_PUBLISH", { tone: "neutral" }),
	],
	// ------------------------------------------------------------ pembelajaran
	lms_courses: [
		tr("activate", "Aktifkan", ["DRAFT"], "ACTIVE", "ACADEMIC_WRITE"),
		tr("archive", "Arsipkan", ["ACTIVE"], "ARCHIVED", "ACADEMIC_WRITE", { tone: "neutral", bulk: true }),
		tr("restore", "Pulihkan", ["ARCHIVED"], "ACTIVE", "ACADEMIC_WRITE", { tone: "neutral" }),
	],
	lms_submissions: [
		tr("grade", "Beri nilai", ["SUBMITTED", "LATE"], "GRADED", "ACADEMIC_WRITE", {
			inputs: [{ name: "score", label: "Nilai", kind: "decimal", required: true, min: 0, max: 100 }, { name: "feedback", label: "Umpan balik", kind: "textarea" }],
			run: (_r, i) => ({ score: Number(i.score), feedback: i.feedback ?? null }),
		}),
		{ key: "return", label: "Kembalikan untuk revisi", permission: "ACADEMIC_WRITE", from: ["SUBMITTED", "LATE", "GRADED"], to: "ASSIGNED", tone: "neutral", inputs: [note("Catatan revisi", true)], run: (_r, i) => ({ feedback: i.note, score: null }) },
	],
	cur_teaching_modules: [
		tr("submit", "Ajukan", ["DRAFT"], "SUBMITTED", "ACADEMIC_WRITE"),
		tr("approve", "Setujui", ["SUBMITTED"], "APPROVED", "APPROVE", { bulk: true }),
		tr("return", "Kembalikan untuk revisi", ["SUBMITTED"], "DRAFT", "APPROVE", { tone: "neutral", inputs: [note("Catatan revisi", true)] }),
		tr("publish", "Terbitkan ke kelas LMS", ["APPROVED"], "PUBLISHED", "CONTENT_PUBLISH", {
			run: (r) => {
				const course = db.first("lms_courses", (c) => c.study_group_id === r.study_group_id && c.subject === r.subject);
				if (!course) throw new Error("COURSE_NOT_FOUND|Kelas LMS untuk rombel dan mapel ini belum ada.");
				const lesson = db.insert("lms_lessons", { course_id: course.id, teaching_module_id: r.id, title: r.title, content: "Disalin dari modul ajar.", position: db.count("lms_lessons", (l) => l.course_id === course.id) + 1, published_at: now() });
				return { published_lesson_id: lesson.id };
			},
			success: () => "Modul ajar disalin menjadi materi di kelas LMS.",
		}),
	],
	cbt_exam_sessions: [
		tr("open", "Buka sesi", ["SCHEDULED"], "OPEN", "ACADEMIC_WRITE", { confirm: "Peserta dapat masuk dengan token ujian setelah sesi dibuka." }),
		tr("close", "Tutup sesi", ["OPEN"], "CLOSED", "ACADEMIC_WRITE", {
			tone: "danger",
			confirm: "Semua percobaan yang masih berlangsung akan dikirim otomatis.",
			run: (r) => {
				for (const a of db.where("cbt_student_attempts", (x) => x.session_id === r.id && x.status === "IN_PROGRESS")) db.update("cbt_student_attempts", a.id, { status: "SUBMITTED", submitted_at: now() });
				return undefined;
			},
		}),
	],
	cbt_student_attempts: [tr("grade", "Nilai esai", ["SUBMITTED"], "GRADED", "ACADEMIC_WRITE", { inputs: [{ name: "score", label: "Nilai akhir", kind: "decimal", required: true, min: 0, max: 100 }], run: (_r, i) => ({ score: Number(i.score) }) })],
	grd_scores: [
		tr("finalize", "Kunci nilai", ["DRAFT"], "FINAL", "ACADEMIC_WRITE", { bulk: true, confirm: "Nilai final hanya dapat dibuka kembali oleh kepala sekolah." }),
		tr("unlock", "Buka kunci", ["FINAL"], "DRAFT", "APPROVE", { tone: "neutral", inputs: [reason()] }),
	],
	rpt_cards: [
		tr("publish", "Terbitkan rapor", ["DRAFT"], "PUBLISHED", "ACADEMIC_WRITE", { run: () => ({ published_at: now() }), bulk: true, confirm: "Rapor yang terbit dapat dilihat siswa dan wali di portal." }),
		tr("unpublish", "Tarik rapor", ["PUBLISHED"], "DRAFT", "APPROVE", { tone: "neutral", inputs: [reason()] }),
	],
	edu_academic_periods: [
		{
			key: "activate",
			label: "Aktifkan semester",
			permission: "ACADEMIC_WRITE",
			when: (r) => !r.is_active,
			confirm: "Semester aktif lain di lembaga ini dinonaktifkan; tahun ajarannya ikut aktif.",
			run: (r) => {
				for (const p of db.where("edu_academic_periods", (x) => !!x.is_active && x.scope_id === r.scope_id)) db.update("edu_academic_periods", p.id, { is_active: false });
				if (r.academic_year_id) {
					for (const y of db.where("edu_academic_years", (x) => x.scope_id === r.scope_id && x.status === "ACTIVE" && x.id !== r.academic_year_id)) db.update("edu_academic_years", y.id, { status: "ARCHIVED" });
					db.update("edu_academic_years", String(r.academic_year_id), { status: "ACTIVE" });
				}
				return { is_active: true };
			},
			success: (r) => `${String(r.name)} menjadi semester aktif ${unitInfo(String(r.scope_id))?.short ?? ""}. Jadwal, presensi, nilai, dan rapor baru memakai semester ini.`,
		},
	],
	pt_krs_entries: [
		tr("submit", "Ajukan", ["DRAFT"], "SUBMITTED", "SELF_SERVICE"),
		tr("approve", "Setujui (PA)", ["SUBMITTED"], "APPROVED", "ACADEMIC_WRITE", { bulk: true }),
		tr("reject", "Tolak", ["SUBMITTED"], "REJECTED", "ACADEMIC_WRITE", { tone: "danger", inputs: [reason()] }),
		tr("fix", "Perbaiki", ["REJECTED"], "DRAFT", "SELF_SERVICE", { tone: "neutral" }),
	],
	pt_mbkm_rpl_conversions: [
		tr("approve", "Setujui konversi", ["PROPOSED"], "APPROVED", "ACADEMIC_WRITE"),
		tr("reject", "Tolak", ["PROPOSED"], "REJECTED", "ACADEMIC_WRITE", { tone: "danger", inputs: [reason()] }),
	],
	pt_theses: [
		tr("seminar", "Lanjut ke seminar", ["PROPOSAL"], "SEMINAR", "ACADEMIC_WRITE"),
		tr("defense", "Lanjut ke sidang", ["SEMINAR"], "DEFENSE", "ACADEMIC_WRITE"),
		tr("revision", "Masuk revisi", ["DEFENSE"], "REVISION", "ACADEMIC_WRITE"),
		tr("graduate", "Nyatakan lulus", ["REVISION"], "GRADUATED", "ACADEMIC_WRITE", { run: () => ({ decided_on: today() }) }),
	],
	// ------------------------------------------------------------ perpustakaan
	lib_book_copies: [
		tr("lost", "Tandai hilang", ["AVAILABLE", "LOANED"], "LOST", "ACADEMIC_WRITE", { tone: "danger" }),
		tr("damaged", "Tandai rusak", ["AVAILABLE"], "DAMAGED", "ACADEMIC_WRITE", { tone: "neutral" }),
		tr("available", "Kembali tersedia", ["LOST", "DAMAGED"], "AVAILABLE", "ACADEMIC_WRITE"),
	],
	lib_circulations: [
		tr("return", "Catat kembali", ["LOANED", "OVERDUE"], "RETURNED", "ACADEMIC_WRITE", {
			run: (r) => {
				const late = Math.max(0, Math.round((new Date(today()).getTime() - new Date(String(r.due_on)).getTime()) / 86_400_000));
				db.update("lib_book_copies", String(r.copy_id), { status: "AVAILABLE" });
				return { returned_on: today(), fine_amount_minor: late * 1_000_00 };
			},
			success: (r) => (Number(r.fine_amount_minor) > 0 ? `Dikembalikan; denda ${rupiah(r.fine_amount_minor)}.` : "Dikembalikan tepat waktu."),
			bulk: true,
		}),
		{ key: "extend", label: "Perpanjang 7 hari", permission: "ACADEMIC_WRITE", from: ["LOANED"], tone: "neutral", run: (r) => ({ due_on: isoDate(new Date(new Date(String(r.due_on)).getTime() + 7 * 86_400_000)) }) },
	],
	// ------------------------------------------------------------ kesiswaan, BK, asrama, industri
	bk_cases: [
		tr("monitor", "Pantau", ["OPEN"], "MONITORING", "COUNSELING_WRITE"),
		tr("close", "Tutup kasus", ["MONITORING"], "CLOSED", "COUNSELING_WRITE", { inputs: [note("Ringkasan penutupan", true)] }),
		tr("reopen", "Buka kembali", ["CLOSED"], "OPEN", "COUNSELING_WRITE", { tone: "neutral", inputs: [reason()] }),
	],
	bk_sessions: [
		tr("schedule", "Jadwalkan", ["REQUESTED"], "SCHEDULED", "COUNSELING_WRITE", { inputs: [{ name: "scheduled_at", label: "Waktu sesi", kind: "datetime", required: true }], run: (_r, i) => ({ scheduled_at: i.scheduled_at }) }),
		tr("done", "Selesai", ["SCHEDULED"], "DONE", "COUNSELING_WRITE", { inputs: [{ name: "notes", label: "Catatan sesi", kind: "textarea", required: true }], run: (_r, i) => ({ notes: i.notes }) }),
		tr("cancel", "Batalkan", ["REQUESTED", "SCHEDULED"], "CANCELLED", "COUNSELING_WRITE", { tone: "danger", inputs: [reason()] }),
	],
	bk_case_access: [{ key: "revoke", label: "Cabut akses", permission: "COUNSELING_WRITE", tone: "danger", when: (r) => !r.expires_at || new Date(String(r.expires_at)) > new Date(), run: () => ({ expires_at: now() }) }],
	saf_evote_elections: [
		tr("open", "Buka pemungutan", ["DRAFT"], "OPEN", "ACADEMIC_WRITE", { blocked: (r) => (db.count("saf_evote_voter_roll", (v) => v.election_id === r.id) === 0 ? "Daftar pemilih tetap (DPT) masih kosong." : null) }),
		tr("close", "Tutup pemungutan", ["OPEN"], "CLOSED", "ACADEMIC_WRITE", { tone: "danger", confirm: "Pemilih yang belum memilih tidak dapat memilih lagi." }),
		tr("publish", "Umumkan hasil", ["CLOSED"], "PUBLISHED", "ACADEMIC_WRITE"),
	],
	edu_leave_permits: [
		tr("approve", "Izinkan", ["REQUESTED"], "APPROVED", "ACADEMIC_WRITE", { bulk: true }),
		tr("reject", "Tolak", ["REQUESTED"], "REJECTED", "ACADEMIC_WRITE", { tone: "danger", inputs: [reason()] }),
		tr("returned", "Catat kembali", ["APPROVED"], "RETURNED", "ACADEMIC_WRITE"),
	],
	edu_dorm_placements: [tr("end", "Akhiri penempatan", ["ACTIVE"], "ENDED", "ACADEMIC_WRITE", { tone: "neutral", run: () => ({ ends_on: today() }) })],
	ind_pkl_placements: [
		tr("start", "Mulai PKL", ["PLANNED"], "ACTIVE", "ACADEMIC_WRITE"),
		tr("complete", "Selesaikan", ["ACTIVE"], "COMPLETED", "ACADEMIC_WRITE"),
	],
	ind_pkl_daily_journals: [tr("validate", "Validasi", ["PENDING"], "VALIDATED", "ACADEMIC_WRITE", { run: () => ({ validated_at: now() }), bulk: true })],
	ind_bkk_jobs: [
		tr("close", "Tutup lowongan", ["OPEN"], "CLOSED", "ACADEMIC_WRITE", { tone: "neutral" }),
		tr("reopen", "Buka kembali", ["CLOSED"], "OPEN", "ACADEMIC_WRITE"),
	],
	// ------------------------------------------------------------ perguruan tinggi
	pddikti_sync_jobs: [
		tr("run", "Jalankan", ["QUEUED"], "RUNNING", "MANAGE", { run: () => ({ started_at: now() }) }),
		tr("finish", "Selesaikan (simulasi)", ["RUNNING"], "SUCCESS", "MANAGE", { run: () => ({ finished_at: now(), transport_status: "SENT", transport_attempts: 1 }) }),
		tr("retry", "Ulangi", ["FAILED"], "QUEUED", "MANAGE", { run: () => ({ last_error: null, error_rows: 0, errors: [] }) }),
		{ key: "dispatch", label: "Kirim ke feeder", permission: "MANAGE", from: ["SUCCESS"], tone: "neutral", when: (r) => r.direction === "PUSH" && r.transport_status !== "SENT", blocked: (r) => (!r.preflight_passed ? "Pre-flight belum lolos." : null), run: (r) => ({ transport_status: "SENT", transport_attempts: Number(r.transport_attempts) + 1 }) },
	],
	pddikti_sync_configs: [
		{ key: "toggle", label: "Aktif/nonaktifkan", permission: "MANAGE", tone: "neutral", run: (r) => ({ is_active: !r.is_active }) },
		{ key: "test", label: "Uji koneksi", permission: "MANAGE", tone: "neutral", success: (r) => (r.is_active ? "Koneksi ke feeder berhasil (simulasi)." : "Konfigurasi nonaktif.") },
	],
	lppm_grants: [
		tr("review", "Tandai direview", ["PROPOSED"], "REVIEWED", "ACADEMIC_WRITE", { inputs: [note("Catatan review")], run: (_r, i) => ({ review_note: i.note ?? null }) }),
		tr("approve", "Setujui", ["REVIEWED"], "APPROVED", "ACADEMIC_WRITE"),
		tr("contract", "Kontrakkan", ["APPROVED"], "CONTRACTED", "ACADEMIC_WRITE"),
		tr("monev", "Monev", ["CONTRACTED"], "MONEV", "ACADEMIC_WRITE"),
		tr("close", "Tutup", ["MONEV"], "CLOSED", "ACADEMIC_WRITE"),
		tr("reject", "Tolak", ["PROPOSED", "REVIEWED"], "REJECTED", "ACADEMIC_WRITE", { tone: "danger", inputs: [reason()], run: (_r, i) => ({ review_note: i.reason }) }),
	],
	lppm_campus_activities: [
		tr("approve", "Setujui", ["PROPOSED"], "APPROVED", "ACADEMIC_WRITE"),
		tr("done", "Tandai selesai", ["APPROVED"], "DONE", "ACADEMIC_WRITE"),
	],
	jrn_submissions: [
		tr("review", "Kirim ke reviewer", ["SUBMITTED"], "UNDER_REVIEW", "ACADEMIC_WRITE"),
		tr("accept", "Terima", ["UNDER_REVIEW"], "ACCEPTED", "APPROVE"),
		tr("reject", "Tolak", ["UNDER_REVIEW", "SUBMITTED"], "REJECTED", "APPROVE", { tone: "danger", inputs: [reason()] }),
		tr("publish", "Terbitkan", ["ACCEPTED"], "PUBLISHED", "APPROVE", { blocked: (r) => (!r.issue_id ? "Tempatkan naskah pada terbitan lebih dulu (FR-PT-03)." : null) }),
	],
	jrn_peer_reviews: [
		{
			key: "complete",
			label: "Selesaikan review",
			permission: "ACADEMIC_WRITE",
			when: (r) => !r.completed_at,
			inputs: [{ name: "recommendation", label: "Rekomendasi", kind: "select", required: true, options: ["ACCEPT", "MINOR_REVISION", "MAJOR_REVISION", "REJECT"].map((v) => ({ value: v, label: v })) }, { name: "comments", label: "Komentar", kind: "textarea" }],
			run: (_r, i) => ({ recommendation: i.recommendation, comments: i.comments ?? null, completed_at: now() }),
		},
	],
	repo_items: [
		tr("publish", "Terbitkan", ["DRAFT"], "PUBLISHED", "CONTENT_PUBLISH", { bulk: true }),
		tr("withdraw", "Tarik", ["PUBLISHED"], "WITHDRAWN", "CONTENT_PUBLISH", { tone: "danger", inputs: [reason()] }),
	],
	qa_ami_cycles: [
		tr("start", "Mulai siklus", ["PLANNED"], "RUNNING", "ACADEMIC_WRITE"),
		tr("close", "Tutup siklus", ["RUNNING"], "CLOSED", "ACADEMIC_WRITE", { tone: "neutral" }),
	],
	qa_ami_findings: [
		tr("progress", "Mulai tindak lanjut", ["OPEN"], "IN_PROGRESS", "ACADEMIC_WRITE"),
		tr("close", "Tutup temuan", ["IN_PROGRESS"], "CLOSED", "ACADEMIC_WRITE", {
			blocked: (r) => {
				const ptk = db.where("qa_ptk_actions", (p) => p.finding_id === r.id);
				if (ptk.length === 0) return "Belum ada tindakan koreksi (PTK).";
				return ptk.some((p) => !p.verified_at) ? "Semua PTK harus terverifikasi." : null;
			},
		}),
	],
	qa_ptk_actions: [{ key: "verify", label: "Verifikasi", permission: "ACADEMIC_WRITE", when: (r) => !r.verified_at, run: () => ({ verified_at: now(), verified_by: "Siti Rahmawati, S.Pd." }), bulk: true }],
	qa_spme_accreditations: [
		tr("submit", "Ajukan", ["DRAFT"], "SUBMITTED", "ACADEMIC_WRITE"),
		tr("assess", "Tandai dinilai", ["SUBMITTED"], "ASSESSED", "ACADEMIC_WRITE", { inputs: [{ name: "score", label: "Skor", kind: "decimal", required: true }], run: (_r, i) => ({ score: Number(i.score) }) }),
	],
	// ------------------------------------------------------------ inti
	core_users: [
		tr("disable", "Nonaktifkan", ["ACTIVE", "LOCKED"], "DISABLED", "MANAGE", { tone: "danger", confirm: "Sesi aktif pengguna dicabut." }),
		tr("enable", "Aktifkan", ["DISABLED"], "ACTIVE", "MANAGE"),
		tr("unlock", "Buka kunci", ["LOCKED"], "ACTIVE", "MANAGE"),
		{ key: "reinvite", label: "Kirim ulang undangan", permission: "MANAGE", from: ["INVITED"], tone: "neutral", success: () => "Tautan aktivasi baru (berlaku 7 hari) dikirim." },
	],
	core_units: [
		tr("deactivate", "Nonaktifkan unit", ["ACTIVE"], "INACTIVE", "MANAGE", { tone: "danger" }),
		tr("activate", "Aktifkan unit", ["INACTIVE"], "ACTIVE", "MANAGE"),
	],
	// ============================================================ revisi 1796977994
	edu_academic_years: [
		tr("activate", "Aktifkan tahun ajaran", ["PLANNED"], "ACTIVE", "ACADEMIC_WRITE", {
			confirm: "Tahun ajaran aktif sebelumnya di lembaga ini diarsipkan.",
			run: (r) => {
				for (const y of db.where("edu_academic_years", (x) => x.scope_id === r.scope_id && x.status === "ACTIVE")) db.update("edu_academic_years", y.id, { status: "ARCHIVED" });
				return undefined;
			},
		}),
		tr("archive", "Arsipkan", ["ACTIVE"], "ARCHIVED", "ACADEMIC_WRITE", { tone: "neutral" }),
	],
	edu_subjects: [
		tr("deactivate", "Nonaktifkan mapel", ["ACTIVE"], "INACTIVE", "ACADEMIC_WRITE", { tone: "neutral", blocked: (r) => (db.count("edu_teaching_assignments", (a) => a.subject_id === r.id && a.status === "ACTIVE") > 0 ? "Masih ada penugasan mengajar aktif untuk mapel ini." : null) }),
		tr("activate", "Aktifkan mapel", ["INACTIVE"], "ACTIVE", "ACADEMIC_WRITE"),
	],
	edu_teaching_assignments: [tr("end", "Akhiri penugasan", ["ACTIVE"], "ENDED", "ACADEMIC_WRITE", { tone: "neutral", bulk: true })],
	edu_rooms: [
		tr("maintenance", "Tandai perbaikan", ["ACTIVE"], "MAINTENANCE", "ACADEMIC_WRITE", { tone: "neutral", inputs: [note("Keterangan perbaikan")] }),
		tr("ready", "Siap dipakai", ["MAINTENANCE"], "ACTIVE", "ACADEMIC_WRITE"),
	],
	edu_promotion_batches: [
		tr("submit", "Ajukan ke kepala sekolah", ["DRAFT"], "SUBMITTED", "ACADEMIC_WRITE", {
			blocked: (r) => {
				const pending = db.count("edu_promotion_items", (i) => i.batch_id === r.id && i.decision === "PENDING");
				return pending ? `${pending} peserta didik belum diputuskan.` : null;
			},
		}),
		tr("approve", "Sahkan (rapat dewan guru)", ["SUBMITTED"], "APPROVED", "APPROVE", {
			inputs: [{ name: "meeting_on", label: "Tanggal rapat pleno", kind: "date", required: true }, { name: "minutes_number", label: "Nomor berita acara", kind: "text", required: true }],
			run: (_r, i) => ({ meeting_on: i.meeting_on, minutes_number: i.minutes_number, decided_by: "Kepala sekolah" }),
		}),
		tr("return", "Kembalikan", ["SUBMITTED"], "DRAFT", "APPROVE", { tone: "neutral", inputs: [note("Catatan perbaikan", true)], run: (_r, i) => ({ note: i.note }) }),
		tr("apply", "Terapkan keputusan", ["APPROVED"], "APPLIED", "ACADEMIC_WRITE", {
			confirm: "Status & tingkat peserta didik diperbarui; proses terkunci setelah diterapkan.",
			run: (r) => {
				applied.set(r.id, applyPromotion(r));
				return undefined;
			},
			success: (r) => applied.get(r.id) ?? "Keputusan diterapkan.",
		}),
	],
	edu_promotion_items: [
		tr("naik", "Naik", ["PENDING", "TINGGAL"], "NAIK", "ACADEMIC_WRITE", { bulk: true, when: (r) => promotionOpen(r, "KENAIKAN") }),
		tr("tinggal", "Tidak naik", ["PENDING", "NAIK"], "TINGGAL", "ACADEMIC_WRITE", { tone: "danger", inputs: [reason("Alasan (wajib, dicatat di berita acara)")], run: (_r, i) => ({ reason: i.reason }), when: (r) => promotionOpen(r, "KENAIKAN") }),
		tr("lulus", "Lulus", ["PENDING", "TIDAK_LULUS"], "LULUS", "ACADEMIC_WRITE", { bulk: true, when: (r) => promotionOpen(r, "KELULUSAN") }),
		tr("tidak_lulus", "Tidak lulus", ["PENDING", "LULUS"], "TIDAK_LULUS", "ACADEMIC_WRITE", { tone: "danger", inputs: [reason()], run: (_r, i) => ({ reason: i.reason }), when: (r) => promotionOpen(r, "KELULUSAN") }),
	],
	stu_transfers: [
		tr("submit", "Ajukan", ["DRAFT"], "SUBMITTED", "ACADEMIC_WRITE", { run: (r) => (r.transfer_number ? undefined : { transfer_number: nextNumber(String(r.scope_id), "TRANSFER", {}) }) }),
		tr("approve", "Setujui (lembaga asal)", ["SUBMITTED"], "APPROVED", "APPROVE", { when: (r) => r.kind !== "IN", success: (r) => (r.kind === "INTERNAL" ? `Menunggu penerimaan di ${unitInfo(String(r.to_unit_id))?.name ?? "lembaga tujuan"}.` : "Disetujui; terapkan untuk menerbitkan surat pindah.") }),
		tr("receive", "Terima di lembaga tujuan", ["APPROVED", "SUBMITTED"], "RECEIVED", "ACADEMIC_WRITE", {
			when: (r) => (r.kind === "INTERNAL" ? r.status === "APPROVED" : r.kind === "IN"),
			inputs: [{ name: "to_group_id", label: "Rombel/kelas tujuan", kind: "entity", ref: "edu_study_groups" }],
			run: (r, i) => ({ to_group_id: i.to_group_id ?? r.to_group_id ?? null }),
		}),
		tr("apply", "Terapkan mutasi", ["RECEIVED", "APPROVED"], "DONE", "ACADEMIC_WRITE", {
			when: (r) => (r.kind === "OUT" ? r.status === "APPROVED" : r.status === "RECEIVED"),
			confirm: "Nomor induk lembaga tujuan diterbitkan, status di lembaga asal diperbarui, NIY tetap.",
			run: (r) => {
				const out = applyTransfer(r);
				applied.set(r.id, out.message);
				return out.patch;
			},
			success: (r) => applied.get(r.id) ?? "Mutasi diterapkan.",
		}),
		tr("reject", "Tolak", ["SUBMITTED", "APPROVED"], "REJECTED", "APPROVE", { tone: "danger", inputs: [reason()] }),
		tr("cancel", "Batalkan", ["DRAFT", "SUBMITTED"], "CANCELLED", "ACADEMIC_WRITE", { tone: "neutral" }),
	],
	hr_positions: [
		tr("deactivate", "Nonaktifkan jabatan", ["ACTIVE"], "INACTIVE", "HR_WRITE", { tone: "neutral" }),
		tr("activate", "Aktifkan jabatan", ["INACTIVE"], "ACTIVE", "HR_WRITE"),
	],
	hr_position_assignments: [
		tr("start", "Mulai menjabat", ["PLANNED"], "ACTIVE", "HR_WRITE"),
		tr("end", "Akhiri jabatan", ["ACTIVE"], "ENDED", "HR_WRITE", { tone: "neutral", inputs: [{ name: "ends_on", label: "Tanggal berakhir", kind: "date", required: true }], run: (_r, i) => ({ ends_on: i.ends_on }) }),
	],
	hr_transfers: [
		tr("submit", "Ajukan", ["DRAFT"], "SUBMITTED", "HR_WRITE"),
		tr("approve", "Setujui (yayasan)", ["SUBMITTED"], "APPROVED", "APPROVE", { inputs: [{ name: "sk_number", label: "Nomor SK", kind: "text", required: true }], run: (_r, i) => ({ sk_number: i.sk_number }) }),
		tr("apply", "Terapkan", ["APPROVED"], "DONE", "HR_WRITE", {
			confirm: "Baris pegawai dan penugasan akun dibuat di lembaga tujuan.",
			run: (r) => {
				applied.set(r.id, applyEmployeeTransfer(r));
				return undefined;
			},
			success: (r) => applied.get(r.id) ?? "Mutasi diterapkan.",
		}),
		tr("reject", "Tolak", ["SUBMITTED"], "REJECTED", "APPROVE", { tone: "danger", inputs: [reason()], run: (_r, i) => ({ reason: i.reason }) }),
	],
	pos_outlets: [
		tr("close", "Tutup outlet", ["OPEN"], "CLOSED", "STORE_MANAGE", { tone: "neutral", inputs: [note("Alasan penutupan")] }),
		tr("open", "Buka outlet", ["CLOSED"], "OPEN", "STORE_MANAGE"),
	],
	pos_products: [
		tr("deactivate", "Hentikan jual", ["ACTIVE"], "INACTIVE", "STORE_MANAGE", { tone: "neutral", bulk: true }),
		tr("activate", "Jual kembali", ["INACTIVE"], "ACTIVE", "STORE_MANAGE"),
		{
			key: "adjust",
			label: "Koreksi stok (opname)",
			permission: "STORE_MANAGE",
			tone: "neutral",
			from: ["ACTIVE", "INACTIVE"],
			inputs: [{ name: "counted", label: "Jumlah fisik dihitung", kind: "number", required: true, min: 0 }, note("Keterangan selisih")],
			run: (r, i) => {
				const diff = Number(i.counted) - Number(r.stock_qty ?? 0);
				db.insert("pos_stock_moves", { scope_type: "INSTITUTION", scope_id: r.scope_id, product_id: r.id, moved_at: now(), kind: "OPNAME", quantity: diff, reference: "Stok opname", note: i.note ?? null });
				return { stock_qty: Number(i.counted) };
			},
			success: (r) => `Stok ${String(r.name)} disesuaikan; selisih tercatat di mutasi stok.`,
		},
	],
	pos_suppliers: [
		tr("deactivate", "Nonaktifkan", ["ACTIVE"], "INACTIVE", "STORE_MANAGE", { tone: "neutral" }),
		tr("activate", "Aktifkan", ["INACTIVE"], "ACTIVE", "STORE_MANAGE"),
	],
	pos_purchases: [
		tr("order", "Kirim pesanan", ["DRAFT"], "ORDERED", "STORE_MANAGE", {
			blocked: (r) => (db.count("pos_purchase_items", (i) => i.purchase_id === r.id) === 0 ? "Tambahkan minimal satu barang." : null),
			run: (r) => (r.purchase_number ? undefined : { purchase_number: `PO/2026/${String(db.count("pos_purchases")).padStart(4, "0")}` }),
		}),
		tr("receive", "Terima barang", ["ORDERED"], "RECEIVED", "STORE_MANAGE", {
			run: (r) => {
				applied.set(r.id, receivePurchase(r));
				return { received_on: today() };
			},
			success: (r) => applied.get(r.id) ?? "Barang diterima.",
		}),
		tr("cancel", "Batalkan", ["DRAFT", "ORDERED"], "CANCELLED", "STORE_MANAGE", { tone: "danger", inputs: [reason()], run: (_r, i) => ({ note: i.reason }) }),
		{ key: "pay", label: "Bayar pemasok", permission: "FINANCE_WRITE", from: ["RECEIVED"], when: (r) => r.payment_status !== "PAID", run: () => ({ payment_status: "PAID" }), success: (r) => `Pembayaran ${rupiah(r.total_minor)} dicatat bendahara (jurnal utang usaha).` },
	],
	pos_shifts: [
		tr("close", "Tutup shift", ["OPEN"], "CLOSED", "STORE_SELL", {
			inputs: [{ name: "closing_cash", label: "Uang tunai di laci", kind: "money", required: true, initial: (r) => Number(r.opening_cash_minor ?? 0) + shiftTotals(r).cash }],
			run: (r, i) => {
				const t = shiftTotals(r);
				const expected = Number(r.opening_cash_minor ?? 0) + t.cash;
				const counted = Number(i.closing_cash);
				return { closed_at: now(), sales_total_minor: t.sales, expected_cash_minor: expected, closing_cash_minor: counted, difference_minor: counted - expected };
			},
			success: (r) => (Number(r.difference_minor) === 0 ? "Shift ditutup; kas sesuai." : `Shift ditutup dengan selisih ${rupiah(r.difference_minor)}; jelaskan saat setor.`),
		}),
		tr("deposit", "Setor ke bendahara", ["CLOSED"], "DEPOSITED", "STORE_SELL", { run: (r) => ({ deposited_minor: Number(r.closing_cash_minor ?? 0) - Number(r.opening_cash_minor ?? 0) }), success: (r) => `Setoran ${rupiah(r.deposited_minor)} menunggu verifikasi bendahara.` }),
		tr("verify", "Verifikasi setoran", ["DEPOSITED"], "VERIFIED", "FINANCE_WRITE", { success: (r) => `Setoran ${rupiah(r.deposited_minor)} diterima; jurnal kas masuk penjualan toko dibuat.` }),
	],
	bk_programs: [
		tr("activate", "Jalankan program", ["DRAFT"], "ACTIVE", "COUNSELING_WRITE"),
		tr("done", "Selesai & evaluasi", ["ACTIVE"], "DONE", "COUNSELING_WRITE", { inputs: [{ name: "evaluation", label: "Evaluasi program", kind: "textarea", required: true }], run: (_r, i) => ({ evaluation: i.evaluation }) }),
	],
	bk_classical_services: [
		tr("done", "Catat pelaksanaan", ["PLANNED"], "DONE", "COUNSELING_WRITE", {
			inputs: [{ name: "evaluation_process", label: "Evaluasi proses", kind: "textarea", required: true }, { name: "evaluation_result", label: "Evaluasi hasil", kind: "textarea", required: true }],
			run: (_r, i) => ({ evaluation_process: i.evaluation_process, evaluation_result: i.evaluation_result }),
		}),
	],
	bk_requests: [
		tr("schedule", "Jadwalkan sesi", ["NEW"], "SCHEDULED", "COUNSELING_WRITE", {
			inputs: [{ name: "scheduled_at", label: "Waktu sesi", kind: "datetime", required: true }],
			run: (r, i) => {
				const counselor = db.first("mod_employees", (e) => e.scope_id === r.scope_id && /BK/.test(String(e.position)));
				const field = r.topic === "KARIR" ? "KARIR" : r.topic === "BELAJAR" ? "BELAJAR" : r.topic === "SOSIAL" || r.topic === "PERUNDUNGAN" ? "SOSIAL" : "PRIBADI";
				const session = db.insert("bk_sessions", { scope_type: "INSTITUTION", scope_id: r.scope_id, student_id: r.student_id, counselor_employee_id: counselor?.id ?? null, trigger_source: "BOOKING", scheduled_at: i.scheduled_at, status: "SCHEDULED", notes: null, share_with_guardian: false, kind: "INDIVIDU", field, topic: String(r.description).slice(0, 80) });
				return { session_id: session.id };
			},
			success: () => "Sesi dijadwalkan; siswa menerima notifikasi di portal.",
		}),
		tr("decline", "Tolak / alihkan", ["NEW"], "DECLINED", "COUNSELING_WRITE", { tone: "neutral", inputs: [reason("Alasan atau rujukan")] }),
		tr("done", "Tandai selesai", ["SCHEDULED"], "DONE", "COUNSELING_WRITE"),
	],
	bk_referrals: [
		tr("send", "Kirim rujukan", ["DRAFT"], "SENT", "COUNSELING_WRITE", { confirm: "Pastikan persetujuan orang tua/wali sudah ada." }),
		tr("accept", "Diterima pihak rujukan", ["SENT"], "ACCEPTED", "COUNSELING_WRITE"),
		tr("done", "Selesai", ["ACCEPTED"], "DONE", "COUNSELING_WRITE", { inputs: [{ name: "result_note", label: "Hasil penanganan", kind: "textarea", required: true }], run: (_r, i) => ({ result_note: i.result_note }) }),
		tr("cancel", "Batalkan", ["DRAFT", "SENT"], "CANCELLED", "COUNSELING_WRITE", { tone: "neutral", inputs: [reason()] }),
	],
	bk_behavior_contracts: [
		tr("fulfill", "Dipenuhi", ["ACTIVE"], "FULFILLED", "COUNSELING_WRITE"),
		tr("violate", "Dilanggar", ["ACTIVE"], "VIOLATED", "COUNSELING_WRITE", { tone: "danger", inputs: [reason("Uraian pelanggaran")] }),
	],
	bk_interest_assessments: [
		tr("complete", "Tandai sudah diisi", ["ASSIGNED"], "COMPLETED", "COUNSELING_WRITE", { bulk: true, run: () => ({ assessed_on: today() }) }),
		tr("analyze", "Analisis hasil", ["COMPLETED"], "ANALYZED", "COUNSELING_WRITE", { inputs: [{ name: "summary", label: "Ringkasan analisis", kind: "textarea", required: true }], run: (_r, i) => ({ summary: i.summary }) }),
	],
	ltr_templates: [
		tr("deactivate", "Nonaktifkan templat", ["ACTIVE"], "INACTIVE", "LETTER_PROCESS", { tone: "neutral" }),
		tr("activate", "Aktifkan templat", ["INACTIVE"], "ACTIVE", "LETTER_PROCESS"),
	],
	ltr_requests: [
		tr("process", "Proses (buat draf surat)", ["SUBMITTED"], "PROCESSING", "LETTER_PROCESS", {
			run: (r) => {
				const tpl = db.get("ltr_templates", r.template_id);
				const student = db.get("mod_students", r.student_id);
				const body = mergeLetter(String(tpl?.body ?? ""), { nama: String(student?.full_name ?? r.requester_name), nomor_induk: String(student?.nis ?? "—"), kelas: String(student?.grade ?? "—"), keperluan: String(r.purpose) });
				const letter = db.insert("mod_letters", { scope_type: "INSTITUTION", scope_id: r.scope_id, letter_number: `DRAF-${db.count("mod_letters") + 1}`, title: String(tpl?.name ?? "Surat"), body, sign_document_id: null, created_by: db.persona.adminUserId, status: "PENDING", template_id: tpl?.id ?? null, recipient: String(student?.full_name ?? r.requester_name), classification_code: tpl?.classification_code ?? null, letter_date: today() });
				return { letter_id: letter.id };
			},
			success: () => "Draf surat dibuat dari templat dan diajukan untuk persetujuan.",
		}),
		tr("approve", "Setujui", ["PROCESSING"], "APPROVED", "APPROVE", {
			run: (r) => {
				const l = db.get("mod_letters", r.letter_id);
				if (l && l.status === "PENDING") db.update("mod_letters", l.id, { status: "APPROVED", letter_number: nextNumber(String(r.scope_id), "LETTER", { classification: String(l.classification_code ?? "PP.03") }) });
				return undefined;
			},
		}),
		tr("sign", "Tandatangani (TTE)", ["APPROVED"], "SIGNED", "APPROVE", {
			run: (r) => {
				const l = db.get("mod_letters", r.letter_id);
				if (l) {
					const doc = db.insert("mod_sign_documents", { scope_type: "INSTITUTION", scope_id: r.scope_id, title: l.title, sha256_hex: "5a1e".padEnd(64, "0"), verification_url: "https://alhikmah.sch.id/verify/baru", signed_by: db.persona.adminUserId, signed_at: now(), status: "SEALED" });
					db.update("mod_letters", l.id, { status: "SIGNED", sign_document_id: doc.id });
				}
				return undefined;
			},
		}),
		tr("done", "Selesai — kirim ke pemohon", ["SIGNED"], "DONE", "LETTER_PROCESS", { success: (r) => `${String(r.requester_name)} dapat mengunduh surat (PDF ber-QR) dari portal.` }),
		tr("reject", "Tolak", ["SUBMITTED", "PROCESSING"], "REJECTED", "LETTER_PROCESS", { tone: "danger", inputs: [reason()], run: (_r, i) => ({ note: i.reason }) }),
	],
	ltr_incoming: [
		tr("dispose", "Disposisikan", ["NEW"], "DISPOSED", "LETTER_PROCESS", {
			inputs: [
				{ name: "to_employee_id", label: "Diteruskan kepada", kind: "person", ref: "mod_employees", required: true },
				{ name: "instruction", label: "Instruksi", kind: "select", required: true, options: ["TINDAK_LANJUTI", "PELAJARI", "HADIRI", "SIAPKAN_JAWABAN", "ARSIPKAN"].map((v) => ({ value: v, label: v.replace(/_/g, " ").toLowerCase() })) },
				{ name: "due_on", label: "Batas waktu", kind: "date" },
				note("Catatan"),
			],
			run: (r, i) => {
				db.insert("ltr_dispositions", { scope_type: "INSTITUTION", scope_id: r.scope_id, incoming_id: r.id, to_employee_id: i.to_employee_id, instruction: i.instruction, note: i.note ?? null, due_on: i.due_on ?? null, status: "SENT", response: null });
				return undefined;
			},
		}),
		tr("done", "Selesai ditindaklanjuti", ["DISPOSED"], "DONE", "LETTER_PROCESS"),
		tr("archive", "Arsipkan", ["DONE", "NEW"], "ARCHIVED", "LETTER_PROCESS", { tone: "neutral", bulk: true }),
	],
	ltr_dispositions: [
		tr("read", "Tandai dibaca", ["SENT"], "READ", "SELF_SERVICE", { tone: "neutral" }),
		tr("done", "Laporkan selesai", ["SENT", "READ"], "DONE", "SELF_SERVICE", { inputs: [{ name: "response", label: "Laporan tindak lanjut", kind: "textarea", required: true }], run: (_r, i) => ({ response: i.response }) }),
	],
	pst_halaqahs: [
		tr("deactivate", "Tutup halaqah", ["ACTIVE"], "INACTIVE", "ACADEMIC_WRITE", { tone: "neutral", blocked: (r) => (db.count("pst_halaqah_members", (m) => m.halaqah_id === r.id) > 0 ? "Pindahkan anggota ke halaqah lain lebih dulu." : null) }),
		tr("activate", "Aktifkan", ["INACTIVE"], "ACTIVE", "ACADEMIC_WRITE"),
	],
	pst_tahfidz_exams: [
		{
			key: "grade",
			label: "Input hasil ujian",
			permission: "ACADEMIC_WRITE",
			from: ["SCHEDULED", "REMEDIAL"],
			tone: "primary",
			inputs: [
				{ name: "fluency", label: "Kelancaran (0–100, bobot 50%)", kind: "number", required: true, min: 0, max: 100 },
				{ name: "tajwid", label: "Tajwid (0–100, bobot 30%)", kind: "number", required: true, min: 0, max: 100 },
				{ name: "fashahah", label: "Fashahah (0–100, bobot 20%)", kind: "number", required: true, min: 0, max: 100 },
			],
			run: (_r, i) => {
				const final = Math.round((Number(i.fluency) * 0.5 + Number(i.tajwid) * 0.3 + Number(i.fashahah) * 0.2) * 10) / 10;
				return { fluency_score: Number(i.fluency), tajwid_score: Number(i.tajwid), fashahah_score: Number(i.fashahah), final_score: final, predicate: pesantrenPredicate(final), status: final >= 60 ? "PASSED" : "REMEDIAL" };
			},
			success: (r) => (r.status === "PASSED" ? `Lulus juz ${String(r.juz)} (${String(r.final_score)}); syahadah dapat diterbitkan.` : `Nilai ${String(r.final_score)} — mengulang (rasib).`),
		},
		{ key: "certificate", label: "Terbitkan syahadah", permission: "ACADEMIC_WRITE", from: ["PASSED"], when: (r) => !r.certificate_number, run: (r) => ({ certificate_number: nextNumber(String(r.scope_id), "CERTIFICATE", {}) }), success: (r) => `Syahadah ${String(r.certificate_number)} terbit (verifikasi QR publik).` },
	],
	pst_violations: [
		tr("sanction", "Tetapkan takzir", ["OPEN"], "SANCTIONED", "ACADEMIC_WRITE", { inputs: [{ name: "sanction", label: "Takzir (sanksi edukatif, tanpa kekerasan)", kind: "textarea", required: true }], run: (_r, i) => ({ sanction: i.sanction }) }),
		tr("close", "Selesai dijalankan", ["SANCTIONED"], "CLOSED", "ACADEMIC_WRITE", { bulk: true }),
		{ key: "notify", label: "Kabari wali", permission: "ACADEMIC_WRITE", tone: "neutral", when: (r) => !r.guardian_notified, run: () => ({ guardian_notified: true }), success: () => "Notifikasi dikirim ke portal wali." },
	],
	pst_visits: [
		tr("checkin", "Wali datang", ["BOOKED"], "CHECKED_IN", "ACADEMIC_WRITE"),
		tr("done", "Selesai", ["CHECKED_IN"], "DONE", "ACADEMIC_WRITE", { bulk: true }),
		tr("cancel", "Batalkan", ["BOOKED"], "CANCELLED", "ACADEMIC_WRITE", { tone: "neutral" }),
	],
	crs_programs: [
		tr("deactivate", "Tutup program", ["ACTIVE"], "INACTIVE", "ACADEMIC_WRITE", { tone: "neutral", blocked: (r) => (db.count("crs_batches", (b) => b.program_id === r.id && (b.status === "OPEN" || b.status === "RUNNING")) > 0 ? "Masih ada angkatan yang dibuka/berjalan." : null) }),
		tr("activate", "Buka program", ["INACTIVE"], "ACTIVE", "ACADEMIC_WRITE"),
	],
	crs_batches: [
		tr("start", "Mulai angkatan", ["OPEN"], "RUNNING", "ACADEMIC_WRITE", {
			blocked: (r) => (db.count("crs_enrollments", (e) => e.batch_id === r.id && e.status === "REGISTERED") < 3 ? "Minimal 3 peserta terdaftar." : null),
			run: (r) => {
				for (const e of db.where("crs_enrollments", (x) => x.batch_id === r.id && x.status === "REGISTERED")) db.update("crs_enrollments", e.id, { status: "ACTIVE" });
				return undefined;
			},
		}),
		tr("finish", "Selesaikan angkatan", ["RUNNING"], "FINISHED", "ACADEMIC_WRITE", {
			confirm: "Nilai akhir dihitung dari penilaian unit; peserta kompeten berstatus lulus.",
			run: (r) => {
				for (const e of db.where("crs_enrollments", (x) => x.batch_id === r.id && x.status === "ACTIVE")) {
					const scores = db.where("crs_assessments", (a) => a.enrollment_id === e.id).map((a) => Number(a.score));
					const avg = scores.length ? Math.round((scores.reduce((a, b) => a + b, 0) / scores.length) * 10) / 10 : 0;
					db.update("crs_enrollments", e.id, { final_score: avg, predicate: avg >= 86 ? "SANGAT_BAIK" : avg >= 71 ? "BAIK" : avg >= 56 ? "CUKUP" : "KURANG", status: avg >= 70 ? "COMPLETED" : "FAILED" });
				}
				return undefined;
			},
		}),
		tr("cancel", "Batalkan angkatan", ["OPEN"], "CANCELLED", "ACADEMIC_WRITE", { tone: "danger", inputs: [reason()] }),
	],
	crs_enrollments: [
		tr("activate", "Aktifkan peserta", ["REGISTERED"], "ACTIVE", "ACADEMIC_WRITE", { bulk: true, blocked: (r) => (r.payment_status === "UNPAID" ? "Biaya kursus belum dibayar (minimal cicilan pertama)." : null) }),
		tr("complete", "Nyatakan lulus", ["ACTIVE"], "COMPLETED", "ACADEMIC_WRITE", { blocked: (r) => (db.count("crs_assessments", (a) => a.enrollment_id === r.id && a.result === "BELUM_KOMPETEN") > 0 ? "Masih ada unit belum kompeten; jadwalkan uji ulang." : null) }),
		tr("fail", "Tidak lulus", ["ACTIVE"], "FAILED", "ACADEMIC_WRITE", { tone: "danger", inputs: [reason()] }),
		tr("withdraw", "Mengundurkan diri", ["REGISTERED", "ACTIVE"], "WITHDRAWN", "ACADEMIC_WRITE", { tone: "neutral", inputs: [reason()] }),
		{
			key: "certify",
			label: "Terbitkan sertifikat",
			permission: "ACADEMIC_WRITE",
			from: ["COMPLETED"],
			when: (r) => db.count("crs_certificates", (c) => c.enrollment_id === r.id && c.kind === "KURSUS") === 0,
			run: (r) => {
				const program = db.get("crs_programs", db.get("crs_batches", r.batch_id)?.program_id);
				db.insert("crs_certificates", { scope_type: "INSTITUTION", scope_id: r.scope_id, enrollment_id: r.id, certificate_number: nextNumber(String(r.scope_id), "CERTIFICATE", { program: String(program?.code ?? "UMUM") }), kind: "KURSUS", issued_on: today(), qr_token: "qr", status: "ISSUED" });
				return undefined;
			},
			success: () => "Sertifikat terbit dan dapat diverifikasi lewat QR.",
		},
	],
	crs_sessions: [
		tr("done", "Catat sesi selesai", ["PLANNED"], "DONE", "ACADEMIC_WRITE", { inputs: [{ name: "journal_note", label: "Jurnal instruktur", kind: "textarea", required: true }], run: (_r, i) => ({ journal_note: i.journal_note }) }),
		tr("cancel", "Batalkan sesi", ["PLANNED"], "CANCELLED", "ACADEMIC_WRITE", { tone: "neutral", inputs: [reason()] }),
	],
	crs_certificates: [tr("revoke", "Cabut sertifikat", ["ISSUED"], "REVOKED", "ACADEMIC_WRITE", { tone: "danger", inputs: [reason()], confirm: "Verifikasi QR akan menampilkan sertifikat sebagai DICABUT." })],
	pt_grades: [
		tr("finalize", "Finalkan nilai", ["DRAFT"], "FINAL", "ACADEMIC_WRITE", {
			bulk: true,
			blocked: (r) => ([r.assignment_score, r.midterm_score, r.final_exam_score, r.participation_score].some((v) => v === null || v === undefined || v === "") ? "Lengkapi tugas, UTS, UAS, dan partisipasi." : null),
			run: (r) => {
				const final = Math.round((Number(r.assignment_score) * 0.25 + Number(r.midterm_score) * 0.3 + Number(r.final_exam_score) * 0.35 + Number(r.participation_score) * 0.1) * 100) / 100;
				return { final_score: final, ...ptLetter(final) };
			},
		}),
		tr("revise", "Revisi nilai", ["FINAL"], "REVISED", "APPROVE", {
			tone: "neutral",
			inputs: [{ name: "final_score", label: "Nilai akhir baru", kind: "decimal", required: true, min: 0, max: 100 }, reason("Alasan revisi (dicatat di audit)")],
			run: (_r, i) => ({ final_score: Number(i.final_score), ...ptLetter(Number(i.final_score)) }),
		}),
	],
	pt_academic_leaves: [
		tr("approve", "Setujui cuti", ["SUBMITTED"], "APPROVED", "ACADEMIC_WRITE", {
			run: (r) => {
				db.update("mod_students", String(r.student_id), { status: "ON_LEAVE" });
				const sem = db.first("pt_student_semesters", (s) => s.student_id === r.student_id && s.period_id === r.period_id);
				if (sem) db.update("pt_student_semesters", sem.id, { status: "CUTI" });
				return undefined;
			},
			success: () => "Cuti disetujui; status semester CUTI (dilaporkan ke PDDIKTI).",
		}),
		tr("reject", "Tolak", ["SUBMITTED"], "REJECTED", "ACADEMIC_WRITE", { tone: "danger", inputs: [reason()] }),
	],
	pt_ceremonies: [
		tr("open", "Buka pendaftaran wisuda", ["PLANNED"], "OPEN", "ACADEMIC_WRITE"),
		tr("done", "Selesai", ["OPEN"], "DONE", "ACADEMIC_WRITE", { tone: "neutral" }),
	],
	pt_class_offerings: [
		tr("close", "Tutup kelas", ["OPEN"], "CLOSED", "ACADEMIC_WRITE", { tone: "neutral" }),
		tr("open", "Buka kelas", ["CLOSED"], "OPEN", "ACADEMIC_WRITE"),
	],
	pt_courses: [
		tr("deactivate", "Nonaktifkan MK", ["ACTIVE"], "INACTIVE", "ACADEMIC_WRITE", { tone: "neutral" }),
		tr("activate", "Aktifkan MK", ["INACTIVE"], "ACTIVE", "ACADEMIC_WRITE"),
	],
};

export function statusField(table: string): string | undefined {
	if (STATUS_FIELD[table]) return STATUS_FIELD[table];
	return SCHEMA[table]?.columns.some((c) => c.name === "status" && c.enum) ? "status" : undefined;
}

export function actionsFor(table: string): RowAction[] {
	return ACTIONS[table] ?? [];
}

/** Aksi yang relevan untuk status baris saat ini. */
export function availableActions(table: string, row: Row, field = "status"): RowAction[] {
	const status = String(row[field] ?? "");
	return actionsFor(table).filter((a) => (!a.from || a.from.includes("*") || a.from.includes(status)) && (!a.when || a.when(row)));
}

export function describe(table: string, row: Row): string {
	return titleOf(table, row);
}
