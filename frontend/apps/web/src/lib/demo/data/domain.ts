// Logika domain lintas modul untuk aksi demo: penomoran (core_sequences/core_number_formats), NIY,
// pendaftaran ke lembaga lain, penerapan mutasi & kenaikan kelas, stok toko, dan setoran shift kasir.
// Bentuknya mengikuti rancangan endpoint target; diganti panggilan API saat backend tersedia.
import { isoDate } from "../core/format";
import type { Row } from "../core/types";
import { db } from "./db.svelte";
import { FOUNDATION, unitInfo } from "./units";

const ROMAN = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII"];

function today(): string {
	return isoDate(new Date());
}

/** Tahun hijriah perkiraan untuk tanggal Masehi (cukup untuk penomoran; tampilan memakai Intl). */
export function hijriYear(date = new Date()): number {
	try {
		const part = new Intl.DateTimeFormat("en-u-ca-islamic", { year: "numeric" }).formatToParts(date).find((p) => p.type === "year");
		return Number(part?.value ?? 1448) || 1448;
	} catch {
		return 1448;
	}
}

export interface NumberContext {
	year?: number;
	entryYear?: number;
	classification?: string;
	prodiCode?: string;
	program?: string;
}

/** Render pola nomor (tanpa menaikkan urutan) — dipakai pratinjau di halaman penomoran. */
export function renderPattern(pattern: string, seq: number, ctx: NumberContext = {}, padding = 4): string {
	const now = new Date();
	const year = ctx.year ?? now.getFullYear();
	const entry = ctx.entryYear ?? year;
	return pattern
		.replace(/\{SEQ:(\d)\}/g, (_m, n: string) => String(seq).padStart(Number(n), "0"))
		.replace(/\{SEQ\}/g, String(seq).padStart(padding, "0"))
		.replace(/\{TAHUN_MASUK\}/g, String(entry))
		.replace(/\{TAHUN_HIJRIAH\}/g, String(hijriYear(now)))
		.replace(/\{TAHUN\}/g, String(year))
		.replace(/\{YY\}/g, String(entry).slice(2))
		.replace(/\{BULAN_ROMAWI\}/g, ROMAN[now.getMonth()] ?? "I")
		.replace(/\{KLASIFIKASI\}/g, ctx.classification ?? "PP.03")
		.replace(/\{KODE_PRODI\}/g, ctx.prodiCode ?? "101")
		.replace(/\{PROGRAM\}/g, ctx.program ?? "UMUM");
}

/** Ambil nomor berikutnya dan naikkan urutan (setara `core_sequences` + format lembaga). */
export function nextNumber(scope: string, subject: string, ctx: NumberContext = {}): string {
	const format = db.first("core_number_formats", (f) => f.scope_id === scope && f.subject === subject);
	if (!format) return `${unitInfo(scope)?.code ?? FOUNDATION.code}-${Date.now().toString().slice(-6)}`;
	const seq = Number(format.next_value ?? 1);
	db.update("core_number_formats", format.id, { next_value: seq + 1 });
	return renderPattern(String(format.pattern), seq, ctx, Number(format.padding ?? 4));
}

/** Terbitkan NIY bila orang belum punya; NIY tidak berubah seumur hidup di yayasan. */
export function ensureFoundationNumber(personId: unknown, entryYear?: number): string | null {
	const person = db.get("core_persons", personId);
	if (!person) return null;
	if (person.foundation_number) return String(person.foundation_number);
	const number = nextNumber(FOUNDATION.id, "FOUNDATION_PERSON", { entryYear: entryYear ?? new Date().getFullYear() });
	db.update("core_persons", person.id, { foundation_number: number });
	return number;
}

/** Cari orang berdasarkan NIK atau buat baru (direktori orang tingkat yayasan). */
export function ensurePerson(values: Record<string, unknown>): Row {
	const found = db.first("core_persons", (p) => p.nik === values.nik);
	if (found) return found;
	return db.insert("core_persons", { nik: values.nik, full_name: values.full_name, birth_date: values.birth_date ?? null, gender: values.gender ?? null, birth_place: values.birth_place ?? null, foundation_number: null });
}

function studentNumberContext(unit: string, row: Partial<Row>): NumberContext {
	const program = row.study_program_id ? db.get("pt_study_programs", row.study_program_id) : undefined;
	const PRODI: Record<string, string> = { PAI: "101", PGMI: "102", ESY: "201" };
	return { entryYear: new Date().getFullYear(), prodiCode: PRODI[String(program?.code ?? "PAI")] ?? "101", year: new Date().getFullYear() };
}

/** Daftarkan orang yang sama di lembaga lain: baris peserta didik baru + nomor induk lembaga + penugasan akun. */
export function enrollAt(unit: string, source: Row, groupId: unknown = null, extra: Record<string, unknown> = {}): Row {
	const number = String(extra.nis ?? nextNumber(unit, "STUDENT", studentNumberContext(unit, extra)));
	const group = groupId ? db.get("edu_study_groups", groupId) : undefined;
	const row = db.insert("mod_students", {
		scope_type: "INSTITUTION",
		scope_id: unit,
		nik: source.nik,
		full_name: source.full_name,
		birth_date: source.birth_date,
		birth_place: source.birth_place ?? null,
		gender: source.gender ?? null,
		religion: source.religion ?? "ISLAM",
		address: source.address ?? null,
		person_id: source.person_id ?? ensurePerson(source).id,
		nis: number,
		nisn: source.nisn ?? null,
		grade: group ? String(group.name) : String(extra.grade ?? "—"),
		study_group_id: group?.id ?? null,
		status: "ACTIVE",
		enrolled_on: today(),
		...extra,
	});
	if (group) db.insert("edu_study_group_memberships", { scope_type: "INSTITUTION", scope_id: unit, study_group_id: group.id, student_id: row.id, primary_period_id: group.period_id, joined_on: today() });
	ensureFoundationNumber(row.person_id);
	const account = db.first("core_users", (u) => u.person_id === row.person_id && u.role_code === "STUDENT");
	if (account) {
		db.insert("core_context_memberships", { user_id: account.id, scope_type: "STUDENT", unit_id: unit, role_code: "STUDENT", is_active: true, member_number: number, position_label: `${unitInfo(unit)?.short ?? ""} · ${String(row.grade)}`, starts_on: today(), ends_on: null, is_primary: false });
		if (account.status !== "ACTIVE") db.update("core_users", account.id, { status: "ACTIVE" });
	}
	return row;
}

/** Terapkan mutasi peserta didik yang sudah diterima/disetujui. */
export function applyTransfer(transfer: Row): { patch: Record<string, unknown>; message: string } {
	const student = db.get("mod_students", transfer.student_id);
	if (!student) return { patch: {}, message: "Data peserta didik tidak ditemukan." };
	if (transfer.kind === "OUT") {
		db.update("mod_students", student.id, { status: "TRANSFERRED_OUT" });
		deactivateMembership(student);
		return { patch: { effective_on: transfer.effective_on ?? today() }, message: `${String(student.full_name)} tercatat mutasi keluar ke ${String(transfer.school_name ?? "sekolah tujuan")}; surat keterangan pindah siap dicetak.` };
	}
	if (transfer.kind === "IN") {
		return { patch: { effective_on: transfer.effective_on ?? today() }, message: `${String(student.full_name)} aktif di lembaga ini.` };
	}
	const target = String(transfer.to_unit_id);
	const already = db.first("mod_students", (s) => s.scope_id === target && s.person_id === student.person_id && s.status === "ACTIVE");
	const row = already ?? enrollAt(target, student, transfer.to_group_id, transfer.new_member_number ? { nis: transfer.new_member_number } : {});
	if (student.status === "ACTIVE") {
		db.update("mod_students", student.id, { status: "TRANSFERRED_OUT" });
		deactivateMembership(student);
	}
	return { patch: { new_member_number: row.nis, effective_on: transfer.effective_on ?? today() }, message: `${String(student.full_name)} kini terdaftar di ${unitInfo(target)?.name ?? target} dengan nomor induk ${String(row.nis)}; NIY yayasan tetap ${String(db.get("core_persons", row.person_id)?.foundation_number ?? "—")}.` };
}

function deactivateMembership(student: Row): void {
	for (const m of db.where("core_context_memberships", (x) => x.unit_id === student.scope_id && x.scope_type === "STUDENT" && db.get("core_users", x.user_id)?.person_id === student.person_id)) {
		db.update("core_context_memberships", m.id, { is_active: false, ends_on: today() });
	}
}

/** Terapkan keputusan kenaikan/kelulusan. */
export function applyPromotion(batch: Row): string {
	let naik = 0;
	let tinggal = 0;
	let lulus = 0;
	let seq = 0;
	const unit = unitInfo(String(batch.scope_id));
	for (const item of db.where("edu_promotion_items", (i) => i.batch_id === batch.id)) {
		const student = db.get("mod_students", item.student_id);
		if (!student) continue;
		if (item.decision === "NAIK") {
			naik++;
			db.update("mod_students", student.id, { grade: item.to_group_name ?? student.grade });
		} else if (item.decision === "LULUS") {
			lulus++;
			seq++;
			db.update("mod_students", student.id, { status: "GRADUATED" });
			db.update("edu_promotion_items", item.id, { certificate_number: item.certificate_number ?? `SKL/${unit?.code ?? "AH"}/${new Date().getFullYear()}/${String(seq).padStart(3, "0")}` });
		} else tinggal++;
	}
	return batch.kind === "KELULUSAN" ? `${lulus} peserta didik dinyatakan lulus; nomor SKL terbit. Lanjutkan ke menu Pindah lembaga untuk yang melanjutkan di yayasan.` : `${naik} naik kelas, ${tinggal} tidak naik. Rombel tahun ajaran ${String(batch.academic_year_to)} siap disusun.`;
}

/** Terapkan mutasi pegawai: baris pegawai di lembaga tujuan (orang & NIY sama) + penugasan akun. */
export function applyEmployeeTransfer(transfer: Row): string {
	const emp = db.get("mod_employees", transfer.employee_id);
	if (!emp) return "Data pegawai tidak ditemukan.";
	const target = String(transfer.to_unit_id);
	const number = nextNumber(target, "EMPLOYEE", { entryYear: new Date().getFullYear() });
	const row = db.insert("mod_employees", { ...emp, id: undefined, scope_type: "INSTITUTION", scope_id: target, position: transfer.position_label, status: "ACTIVE", member_number: number, sk_issued_at: new Date().toISOString() });
	const account = db.first("core_users", (u) => u.person_id === emp.person_id && u.role_code !== "STUDENT" && u.role_code !== "GUARDIAN");
	if (account) db.insert("core_context_memberships", { user_id: account.id, scope_type: "INSTITUTION", unit_id: target, role_code: "TEACHER", is_active: true, member_number: number, position_label: String(transfer.position_label), starts_on: transfer.effective_on ?? today(), ends_on: null, is_primary: false });
	if (transfer.kind === "MUTASI") {
		db.update("mod_employees", emp.id, { status: "INACTIVE" });
		for (const m of db.where("core_context_memberships", (x) => x.user_id === account?.id && x.unit_id === emp.scope_id)) db.update("core_context_memberships", m.id, { is_active: false, ends_on: today() });
	}
	void row;
	return `${String(emp.full_name)} ${transfer.kind === "MUTASI" ? "dimutasi" : "mendapat tugas tambahan"} ke ${unitInfo(target)?.name ?? target} (nomor ${number}); akunnya kini bisa beralih lembaga.`;
}

/** Barang pesanan diterima: stok bertambah + mutasi stok PEMBELIAN. */
export function receivePurchase(purchase: Row): string {
	let total = 0;
	for (const item of db.where("pos_purchase_items", (i) => i.purchase_id === purchase.id)) {
		const product = db.get("pos_products", item.product_id);
		if (!product) continue;
		total += Number(item.quantity) * Number(item.cost_minor);
		db.update("pos_products", product.id, { stock_qty: Number(product.stock_qty ?? 0) + Number(item.quantity), cost_minor: item.cost_minor });
		db.insert("pos_stock_moves", { scope_type: "INSTITUTION", scope_id: product.scope_id, product_id: product.id, moved_at: new Date().toISOString(), kind: "PEMBELIAN", quantity: item.quantity, reference: purchase.purchase_number, note: null });
	}
	db.update("pos_purchases", purchase.id, { total_minor: total });
	return `Barang diterima; stok ${db.count("pos_purchase_items", (i) => i.purchase_id === purchase.id)} produk bertambah. Tagihan pemasok menunggu pembayaran bendahara.`;
}

/** Penjualan shift berjalan (untuk penutupan kas). */
export function shiftTotals(shift: Row): { sales: number; cash: number; count: number } {
	let sales = 0;
	let cash = 0;
	let count = 0;
	for (const s of db.where("mod_pos_sales", (x) => x.shift_id === shift.id && x.status !== "VOIDED")) {
		sales += Number(s.total_minor);
		count++;
		if (s.payment_method === "CASH") cash += Number(s.total_minor);
	}
	return { sales: Math.max(sales, Number(shift.sales_total_minor ?? 0)), cash, count };
}
