// Pelengkap data contoh lintas lembaga: memastikan setiap lembaga (SMP, Pondok, PDF, SPM, MDT, STAI, LKP)
// memiliki data realistis di setiap modul yang berlaku untuk kategorinya, bukan hanya SMA.
// Seluruh nama, nomor, dan angka bersifat fiktif dan deterministik (PRNG berbenih).
import type { Row } from "../../core/types";
import * as F from "../faker";
import { FOUNDATION, UNITS, unitInfo, type UnitInfo } from "../units";
import type { SeedCtx, UnitSeed } from "./ctx";
import { schoolDays } from "./helpers";

const ROMAN = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII"];

const REPORT_TYPE_LIST: [string, string, string, string, string][] = [
	["HARIAN", "Rapor Harian", "GANJIL", "2026-07-20", "2026-12-18"],
	["MINGGUAN", "Rapor Mingguan", "GANJIL", "2026-07-20", "2026-12-18"],
	["BULANAN", "Rapor Bulanan", "GANJIL", "2026-11-01", "2026-11-30"],
	["PTS", "Rapor PTS", "GANJIL", "2026-09-21", "2026-10-05"],
	["PAS", "Rapor PAS", "GANJIL", "2026-12-01", "2026-12-18"],
	["PAT", "Rapor PAT", "GENAP", "2027-06-01", "2027-06-18"],
	["SEMESTER_GANJIL", "Rapor Semester Ganjil", "GANJIL", "2026-12-07", "2026-12-19"],
	["SEMESTER_GENAP", "Rapor Semester Genap", "GENAP", "2027-06-07", "2027-06-20"],
	["KENAIKAN_KELAS", "Rapor Kenaikan Kelas", "GENAP", "2027-06-14", "2027-06-25"],
	["PROJEK", "Rapor Projek/Kokurikuler", "GANJIL", "2026-11-16", "2026-12-12"],
];

function unitSubjects(u: UnitInfo): string[] {
	switch (u.category) {
		case "DINIYAH":
			return ["Nahwu", "Shorof", "Fiqh", "Akhlaq"];
		case "PESANTREN":
			return ["Tahfidz", "Fiqh", "Tauhid", "Bahasa Arab"];
		case "HIGHER_ED":
			return ["Ulumul Quran", "Fiqh Muamalah", "Metodologi Penelitian", "Bahasa Arab"];
		case "NON_FORMAL":
			return ["Desain Grafis", "Microsoft Office", "Pemrograman Web", "Administrasi"];
		default:
			return ["Matematika", "Bahasa Indonesia", "Bahasa Inggris", "IPA"];
	}
}

function unitBookTitles(u: UnitInfo): [string, string][] {
	switch (u.category) {
		case "DINIYAH":
		case "PESANTREN":
			return [
				["Matan Al-Ajurrumiyyah", "Ibnu Ajurrum"],
				["Safinatun Najah", "Salim bin Sumair Al-Hadrami"],
				["Ta'lim al-Muta'allim", "Burhanuddin Az-Zarnuji"],
				["Bulughul Maram", "Ibnu Hajar Al-Asqalani"],
			];
		case "HIGHER_ED":
			return [
				["Ulumul Qur'an", "Manna' Khalil Al-Qattan"],
				["Ushul Fiqh", "Abdul Wahhab Khallaf"],
				["Metode Penelitian Pendidikan", "Sugiyono"],
				["Pengantar Ilmu Hukum Islam", "Muhammad Daud Ali"],
			];
		case "NON_FORMAL":
			return [
				["Panduan Praktis Excel untuk Perkantoran", "Tim LKP Al-Hikmah"],
				["Dasar Desain Grafis dengan CorelDRAW & Canva", "Tim Instruktur"],
				["Pengantar Pemrograman Web Modern", "Tim Instruktur"],
				["Komunikasi Kerja & Etika Profesi", "Tim Instruktur"],
			];
		default:
			return [
				["Laskar Pelangi", "Andrea Hirata"],
				["Matematika SMP Kelas VIII", "Kemendikbudristek"],
				["Bahasa Indonesia SMP", "Kemendikbudristek"],
				["IPA Terpadu SMP", "Kemendikbudristek"],
			];
	}
}

function defaultAccountName(u: UnitInfo): string {
	if (u.category === "HIGHER_ED") return "UKT Mahasiswa";
	if (u.category === "NON_FORMAL") return "Biaya Kursus";
	if (u.category === "PESANTREN" || u.category === "DINIYAH") return "Syahriah Santri";
	return "SPP Siswa";
}

function feeAmount(u: UnitInfo): number {
	if (u.category === "HIGHER_ED") return 1_800_000_00;
	if (u.category === "NON_FORMAL") return 650_000_00;
	if (u.category === "PESANTREN") return 550_000_00;
	if (u.category === "DINIYAH") return 150_000_00;
	return 350_000_00;
}

export function seedCrossUnit(ctx: SeedCtx, units: UnitSeed[]): void {
	const { rng, add, rows, at, on, past, inScope } = ctx;
	const hasScope = (table: string, scopeId: string) => rows(table).some((r) => r.scope_id === scopeId);
	const foundationCategories = rows("pos_categories").filter((c) => c.scope_id === FOUNDATION.id);
	const firstPosCat = foundationCategories[0] ?? rows("pos_categories")[0];

	for (const us of units) {
		const u = unitInfo(us.unitId);
		if (!u) continue;
		const emps = us.employees.filter((e) => e.status === "ACTIVE");
		const allEmps = us.employees;
		const studs = us.students.filter((s) => s.status === "ACTIVE");
		const groups = us.groups;
		const firstGroup = groups[0];
		const period = us.period;
		const subjects = unitSubjects(u);
		const staffUser = (role?: string) => {
			if (role) {
				const found = rows("core_users").find((x) => x.role_code === role && x.status === "ACTIVE");
				if (found) return found;
			}
			return ctx.sma.staffUsers.INSTITUTION_ADMIN ?? rows("core_users")[0] as Row;
		};
		const adminUser = staffUser("INSTITUTION_ADMIN");
		const reqUser = staffUser("STAFF");
		const principalEmp = emps.find((e) => /Kepala|Mudir|Ketua|Direktur|Pengasuh/.test(String(e.position))) ?? emps[0] ?? allEmps[0];
		const firstEmp = emps[0] ?? allEmps[0];

		inScope(u.id, () => {
			// 1. Invoicing (diniyah: PDF, SPM, MDT)
			if (!hasScope("mod_invoices", u.id) && studs.length) {
				const fee = feeAmount(u);
				const label = `${defaultAccountName(u)} Desember 2026`;
				studs.slice(0, 18).forEach((s, i) => {
					const status = i % 5 === 0 ? "UNPAID" : i % 5 === 1 ? "PARTIAL" : "PAID";
					const paid = status === "PAID" ? fee : status === "PARTIAL" ? Math.round(fee / 2) : 0;
					const inv = add("mod_invoices", {
						invoice_number: `INV/${u.code}/2026/12/${String(i + 1).padStart(4, "0")}`,
						student_id: s.id,
						total_minor: fee,
						paid_minor: paid,
						status,
						channel: status === "UNPAID" ? null : rng.pick(["VA", "QRIS", "CASH"]),
						created_at: at(-10 + (i % 8), 8, 15),
					});
					add("mod_invoice_ledgers", { invoice_id: inv.id, label, amount_minor: fee });
					if (paid > 0) {
						add("mod_invoice_payments", {
							invoice_id: inv.id,
							amount_minor: paid,
							channel: String(inv.channel ?? "CASH"),
							reference: `PAY-${u.code}-${String(i + 1).padStart(4, "0")}`,
							idempotency_key: `seed-${u.id}-${i + 1}`,
							paid_by_user_id: adminUser.id,
							paid_at: at(-5 + (i % 5), 10, 0),
						});
					}
				});
			}

			// 2. Employee educations
			if (!hasScope("mod_employee_educations", u.id) && allEmps.length) {
				for (const e of allEmps) {
					const yearOut = rng.int(2005, 2023);
					const lvl = String(e.education ?? "S1 Pendidikan");
					add("mod_employee_educations", {
						employee_id: e.id,
						level: lvl.includes("S2") ? "S2" : lvl.includes("D3") ? "D3" : lvl.includes("Pesantren") ? "Ma'had" : "S1",
						year_in: yearOut - 4,
						year_out: yearOut,
						diploma_number: `IJZ/${u.code}/${yearOut}/${rng.digits(5)}`,
					});
				}
			}

			// 3. Approvals (categories, steps, requests)
			if (!hasScope("mod_approval_categories", u.id)) {
				const cats: [string, string, number, string[]][] = [
					["EXPENSE_CLAIM", "Pengajuan Biaya Operasional", 500_000_00, ["PRINCIPAL", "FOUNDATION_ADMIN"]],
					["LEAVE_REQUEST", "Persetujuan Cuti Pegawai", 0, ["PRINCIPAL"]],
					["NEW_STUDENT", "Verifikasi Peserta Didik Baru", 0, ["PRINCIPAL"]],
				];
				const catRows = cats.map(([code, name, min_amount_minor, steps]) => {
					const c = add("mod_approval_categories", { code, name, min_amount_minor });
					steps.forEach((role, idx) => add("mod_approval_steps", { category_id: c.id, step_order: idx + 1, approver_role: role }));
					return c;
				});
				if (!hasScope("mod_approval_requests", u.id)) {
					const statuses = ["PENDING", "APPROVED", "PENDING", "REJECTED"];
					statuses.forEach((status, i) => {
						const c = catRows[i % catRows.length] as Row;
						const entity = i === 2 && studs[0] ? studs[0] : firstEmp ?? studs[0];
						if (!entity) return;
						add("mod_approval_requests", {
							module_code: c.code === "EXPENSE_CLAIM" ? "expenses" : c.code === "LEAVE_REQUEST" ? "time_off" : "students",
							entity_id: entity.id,
							stage: String(c.code),
							status,
							requester_id: reqUser.id,
							decided_by: status === "PENDING" ? null : adminUser.id,
							decided_at: status === "PENDING" ? null : at(-i - 1, 14, 0),
							category_id: c.id,
							current_step: 1,
							decision_note: status === "REJECTED" ? "Mohon lengkapi lampiran terlebih dahulu." : null,
							created_at: at(-i - 2, 9, 0),
						});
					});
				}
			}

			// 4. Accounting (accounts, budgets, balanced journals)
			if (!hasScope("mod_accounts", u.id)) {
				const accDefs: [string, string, string][] = [
					["1101", `Kas ${u.short}`, "ASSET"],
					["1102", `Bank Operasional ${u.short}`, "ASSET"],
					["1201", `Piutang ${defaultAccountName(u)}`, "ASSET"],
					["4101", `Pendapatan ${defaultAccountName(u)}`, "REVENUE"],
					["5101", "Beban Gaji & Tunjangan", "EXPENSE"],
					["5201", "Beban Operasional & ATK", "EXPENSE"],
				];
				const accs = accDefs.map(([code, name, category]) => add("mod_accounts", { code, name, category }));
				const fee = feeAmount(u);
				add("mod_budgets", { name: `RAPBS/RKAS Operasional ${u.short} 2026`, period: "2026", amount_minor: fee * Math.max(studs.length, 20) * 6 });
				add("mod_budgets", { name: `Anggaran Sarpras & ATK ${u.short} 2026`, period: "2026", amount_minor: 25_000_000_00 });

				const jEntries: [string, number, number, number][] = [
					[`Penerimaan ${defaultAccountName(u)} bulan berjalan`, 1, 3, fee * 10],
					["Pembayaran honorarium pegawai bulan lalu", 4, 1, 12_500_000_00],
					["Pembelian ATK dan perlengkapan belajar", 5, 0, 1_750_000_00],
				];
				jEntries.forEach(([desc, debitIdx, creditIdx, amount], i) => {
					const j = add("mod_journals", {
						journal_number: `JRN/${u.code}/2026/${String(i + 1).padStart(4, "0")}`,
						description: desc,
						created_at: at(-i * 7 - 2, 11, 0),
					});
					add("mod_journal_lines", { journal_id: j.id, account_id: (accs[debitIdx] as Row).id, debit_minor: amount, credit_minor: 0 });
					add("mod_journal_lines", { journal_id: j.id, account_id: (accs[creditIdx] as Row).id, debit_minor: 0, credit_minor: amount });
				});
			}

			// 5. Expenses
			if (!hasScope("mod_expense_claims", u.id) && emps.length) {
				const items: [number, string, string][] = [
					[350_000_00, "APPROVED", "Pembelian ATK & spidol"],
					[475_000_00, "PENDING", "Konsumsi rapat dewan pengajar"],
					[220_000_00, "APPROVED", "Transport koordinasi yayasan"],
					[680_000_00, "PENDING", "Perawatan ringan proyektor & kabel"],
				];
				items.forEach(([amount, status, label], i) => {
					add("mod_expense_claims", {
						employee_id: (emps[i % emps.length] as Row).id,
						amount_minor: amount,
						receipt_key: `struk/${u.code.toLowerCase()}-${i + 1}.jpg`,
						note: label,
						status,
						created_at: at(-i * 3 - 1, 10, 0),
					});
				});
			}

			// 6. Wallet
			if (!hasScope("mod_wallets", u.id) && studs.length) {
				studs.slice(0, 12).forEach((s, i) => {
					const balance = rng.int(15, 250) * 1_000_00;
					const w = add("mod_wallets", {
						person_id: s.person_id ?? s.id,
						person_type: "STUDENT",
						balance_minor: balance,
						daily_limit_minor: 50_000_00,
						status: "ACTIVE",
					});
					add("mod_wallet_transactions", { wallet_id: w.id, tx_type: "TOPUP", amount_minor: balance + 25_000_00, note: "Isi saldo awal", created_at: at(-10, 9, 0) });
					add("mod_wallet_transactions", { wallet_id: w.id, tx_type: "DEBIT", amount_minor: 25_000_00, note: `Belanja kantin/koperasi ${u.short}`, created_at: at(-2, 12, 15) });
					if (i < 2) {
						add("mod_savings", { wallet_id: w.id, title: i === 0 ? "Tabungan Kegiatan" : "Tabungan Buku/Kitab", target_minor: 500_000_00, balance_minor: 150_000_00, status: "ACTIVE" });
					}
				});
			}

			// 7. Assets (+ tickets & loans)
			if (!hasScope("mod_assets", u.id)) {
				const assetDefs: [string, number, number][] = [
					[`Proyektor Ruang Utama ${u.short}`, 6_500_000_00, 60],
					[`AC Ruang Kelas 1 ${u.short}`, 4_800_000_00, 84],
					[`Komputer Administrasi ${u.short}`, 8_500_000_00, 48],
					[`Sound System Aula ${u.short}`, 5_200_000_00, 60],
				];
				const assetRows = assetDefs.map(([name, purchase_minor, useful_life_months], i) =>
					add("mod_assets", {
						asset_code: `AST-${u.code}-${String(i + 1).padStart(3, "0")}`,
						name,
						purchase_minor,
						useful_life_months,
						acquired_at: on(-360 - i * 90),
						location: `Gedung ${u.short}`,
						status: "ACTIVE",
					}),
				);
				add("mod_asset_tickets", { asset_id: (assetRows[0] as Row).id, note: "Lampu proyektor mulai redup, perlu pembersihan lensa.", status: "OPEN" });
				add("mod_asset_loans", { asset_id: (assetRows[3] as Row).id, borrower: principalEmp ? String(principalEmp.full_name) : `Panitia ${u.short}`, due_at: on(3), status: "BORROWED" });
			}

			// 8. Inventory
			if (!hasScope("mod_inventory_warehouses", u.id)) {
				const wh = add("mod_inventory_warehouses", { code: `GDG-${u.code}`, name: `Gudang Logistik & ATK ${u.short}` });
				const invItems: [string, string, number][] = [
					["KRT-A4", "Kertas HVS A4 80gsm (rim)", 45],
					["SPD-HTM", "Spidol Whiteboard Hitam", 30],
					["TNT-BLK", "Tinta Printer Hitam", 8],
					["BKU-ABS", "Buku Presensi & Agenda", 20],
				];
				for (const [sku, name, qty] of invItems) {
					const item = add("mod_inventory_items", { warehouse_id: wh.id, sku: `${u.code}-${sku}`, name, unit: "pcs", reorder_level: 10 });
					add("mod_inventory_stock", { item_id: item.id, quantity: qty });
				}
			}

			// 9. POS (outlets, products, sales)
			const existingOutlet = rows("pos_outlets").find((o) => o.scope_id === u.id);
			let outlet = existingOutlet;
			if (!outlet) {
				outlet = add("pos_outlets", {
					name: u.category === "DINIYAH" || u.category === "PESANTREN" ? `Toko Kitab & Koperasi ${u.short}` : `Koperasi & Kantin ${u.short}`,
					kind: u.category === "DINIYAH" || u.category === "PESANTREN" ? "TOKO_KITAB" : "KOPERASI",
					is_active: true,
				});
			}
			if (!rows("pos_products").some((p) => p.scope_id === u.id) && outlet) {
				const prods: [string, string, number][] = u.category === "DINIYAH"
					? [
							["KTB-01", "Kitab Jurumiyah", 18_000_00],
							["KTB-02", "Kitab Safinah", 15_000_00],
							["ATK-01", "Buku Tulis Bergaris", 6_000_00],
						]
					: [
							["MIN-01", "Air Mineral 600ml", 4_000_00],
							["SNK-01", "Roti & Susu", 10_000_00],
							["ATK-01", "Pulpen Hitam", 5_000_00],
						];
				for (const [sku, name, price_minor] of prods) {
					add("pos_products", {
						outlet_id: outlet.id,
						category_id: firstPosCat?.id ?? null,
						sku: `${u.code}-${sku}`,
						name,
						price_minor,
						cost_minor: Math.round(price_minor * 0.7),
						stock_qty: rng.int(20, 80),
						is_active: true,
					});
				}
			}
			if (!hasScope("mod_pos_sales", u.id)) {
				const invItems = rows("mod_inventory_items").filter((x) => x.scope_id === u.id);
				for (let i = 0; i < 6; i++) {
					const qty = rng.int(1, 3);
					const price = rng.pick([5_000_00, 10_000_00, 15_000_00, 20_000_00]);
					const total = qty * price;
					const sale = add("mod_pos_sales", {
						sale_number: `POS/${u.code}/2026/${String(i + 1).padStart(4, "0")}`,
						payment_method: rng.pick(["CASH", "QRIS", "WALLET_CARD"]),
						total_minor: total,
						client_nonce: `seed-pos-${u.id}-${i + 1}`,
						created_at: at(-i, rng.int(8, 14), rng.int(0, 50)),
					});
					if (invItems[0]) {
						add("mod_pos_sale_items", { sale_id: sale.id, item_id: (invItems[i % invItems.length] as Row).id, quantity: qty, price_minor: price });
					}
				}
			}

			// 10. Time off
			if (!hasScope("mod_time_off_balances", u.id) && emps.length) {
				emps.slice(0, 10).forEach((e) => {
					add("mod_time_off_balances", { employee_id: e.id, leave_type: "TAHUNAN", period: "2026", quota_days: 12, used_days: rng.int(0, 4) });
				});
				const scheds = rows("edu_schedules").filter((sc) => sc.scope_id === u.id);
				emps.slice(0, 3).forEach((e, i) => {
					const lr = add("mod_leave_requests", {
						employee_id: e.id,
						leave_type: i === 0 ? "TAHUNAN" : i === 1 ? "SAKIT" : "DINAS",
						start_date: on(i * 2 - 2),
						end_date: on(i * 2 - 1),
						status: i === 0 ? "PENDING" : "APPROVED",
						reason: i === 0 ? "Keperluan keluarga" : i === 1 ? "Istirahat sakit" : "Mengikuti pelatihan",
					});
					if (i === 1 && scheds.length) {
						add("mod_substitute_triggers", { leave_request_id: lr.id, employee_id: e.id, start_date: lr.start_date, end_date: lr.end_date, status: "PENDING" });
					}
				});
			}

			// 11. Payroll
			if (!hasScope("mod_payroll_runs", u.id) && emps.length) {
				const runNov = add("mod_payroll_runs", { period: "2026-11", status: "FINALIZED", created_at: at(-13, 9, 0) });
				const runDec = add("mod_payroll_runs", { period: "2026-12", status: "DRAFT", created_at: at(-1, 9, 0) });
				for (const run of [runNov, runDec]) {
					emps.slice(0, 10).forEach((e) => {
						const base = /Kepala|Mudir|Ketua|Direktur/.test(String(e.position)) ? 4_500_000_00 : 2_800_000_00;
						const allowance = 500_000_00;
						const gross = base + allowance;
						const net = gross - 100_000_00;
						add("mod_payslips", { run_id: run.id, employee_id: e.id, base_minor: base, gross_minor: gross, net_minor: net });
					});
				}
			}

			// 12. Appraisals
			if (!hasScope("mod_appraisal_cycles", u.id) && emps.length) {
				const cycle = add("mod_appraisal_cycles", { name: `Evaluasi Kinerja Semester Ganjil 2026 (${u.short})`, period: "2026/2027 Ganjil", status: "OPEN" });
				emps.slice(0, 6).forEach((e) => {
					add("mod_appraisals", { cycle_id: cycle.id, employee_id: e.id, kpi_score: rng.int(78, 96), note: "Kinerja baik dan disiplin sesuai tugas pokok." });
				});
			}

			// 13. Recruitment
			if (!hasScope("mod_applicants", u.id)) {
				const pos = u.category === "HIGHER_ED" ? "Dosen Tetap" : u.category === "NON_FORMAL" ? "Instruktur" : u.category === "DINIYAH" || u.category === "PESANTREN" ? "Ustadz / Pengajar" : "Guru Mata Pelajaran";
				["SCREENING", "INTERVIEW", "OFFER"].forEach((stage) => {
					const nm = F.personName(rng, rng.pick(["L", "P"])).name;
					add("mod_applicants", { full_name: nm, position: pos, stage, email: F.emailFor(nm, "gmail.com"), phone: F.phone(rng) });
				});
			}

			// 14. ID Cards
			if (!hasScope("mod_id_card_templates", u.id)) {
				const tpl = add("mod_id_card_templates", { name: `Kartu Identitas ${u.short}`, is_default: true });
				const holders = [...studs.slice(0, 8).map((s) => ({ p: s.person_id ?? s.id, n: s.full_name, k: "STUDENT" })), ...emps.slice(0, 4).map((e) => ({ p: e.person_id ?? e.id, n: e.full_name, k: "EMPLOYEE" }))];
				holders.forEach((h, i) => {
					add("mod_id_cards", {
						template_id: tpl.id,
						person_id: h.p,
						holder_name: String(h.n),
						qr_payload: `EDUTREN:${u.code}:${h.k}:${i + 1}`,
						status: "ACTIVE",
					});
				});
			}

			// 15. Letters (templates for diniyah + outgoing, requests, incoming, dispositions)
			let tpls = rows("ltr_templates").filter((t) => t.scope_id === u.id);
			if (!tpls.length) {
				tpls = [
					add("ltr_templates", { name: `Surat Keterangan Aktif (${u.short})`, category: "KETERANGAN", classification_code: "DN.01", body: `Yang bertanda tangan di bawah ini, {{jabatan_penandatangan}} {{nama_lembaga}}, menerangkan bahwa {{nama}} adalah santri aktif tahun ajaran {{tahun_ajaran}}.`, signer_role: u.head, requestable: true, requires_approval: true, status: "ACTIVE" }),
					add("ltr_templates", { name: `Surat Tugas Ustadz (${u.short})`, category: "TUGAS", classification_code: "DN.02", body: `Menugaskan {{nama}} untuk {{keperluan}} pada tanggal {{tanggal}}.`, signer_role: u.head, requestable: true, requires_approval: true, status: "ACTIVE" }),
				];
			}
			let unitLetters = rows("mod_letters").filter((l) => l.scope_id === u.id);
			if (!unitLetters.length) {
				unitLetters = [0, 1, 2, 3].map((i) => {
					const tpl = tpls[i % tpls.length] as Row;
					return add("mod_letters", {
						letter_number: `${String(10 + i).padStart(3, "0")}/${String(tpl.classification_code)}/${u.code}/${ROMAN[11 - (i % 3)]}/2026`,
						title: `${String(tpl.name)} #${i + 1}`,
						body: String(tpl.body),
						template_id: tpl.id,
						classification_code: tpl.classification_code,
						letter_date: on(-i * 5),
						created_by: adminUser.id,
						status: i === 0 ? "DRAFT" : "SIGNED",
					});
				});
			}
			if (!hasScope("ltr_requests", u.id) && tpls.length) {
				studs.slice(0, 3).forEach((s, i) => {
					add("ltr_requests", {
						request_number: `AJS/${u.code}/2026/${String(i + 1).padStart(4, "0")}`,
						template_id: (tpls[0] as Row).id,
						requester_kind: i === 2 ? "WALI" : "SISWA",
						requester_name: String(s.full_name),
						student_id: s.id,
						purpose: "Keperluan administrasi beasiswa / keluarga",
						needed_by: on(5 + i * 2),
						status: i === 0 ? "SUBMITTED" : i === 1 ? "PROCESSING" : "DONE",
					});
				});
			}
			if (!hasScope("ltr_incoming", u.id)) {
				const inc = add("ltr_incoming", {
					agenda_number: `AG-${u.code}-001`,
					received_on: on(-4),
					letter_number: `012/UND/YPAH/2026`,
					letter_date: on(-5),
					sender: FOUNDATION.name,
					subject: `Undangan Koordinasi Semester Ganjil ${u.short}`,
					nature: "PENTING",
					status: "DISPOSED",
				});
				add("ltr_incoming", {
					agenda_number: `AG-${u.code}-002`,
					received_on: on(-1),
					letter_number: `088/EDR/Kemenag/2026`,
					letter_date: on(-2),
					sender: u.category === "NON_FORMAL" ? "Dinas Pendidikan Kota Bandung" : "Kementerian Agama Kota Bandung",
					subject: `Pendataan berkala ${u.short}`,
					nature: "BIASA",
					status: "NEW",
				});
				if (firstEmp) {
					add("ltr_dispositions", { incoming_id: inc.id, to_employee_id: firstEmp.id, instruction: "HADIRI", note: "Mohon hadir tepat waktu.", due_on: on(2), status: "SENT" });
				}
			}

			// 16. Sign documents
			if (!hasScope("mod_sign_documents", u.id)) {
				unitLetters.slice(0, 2).forEach((l, i) => {
					add("mod_sign_documents", {
						title: String(l.title),
						sha256_hex: rng.digits(64).slice(0, 64),
						verification_url: `https://edutren.raporta.web.id/verifikasi/${u.code.toLowerCase()}-${i + 1}`,
						pdf_bytes: 124_500 + i * 18_200,
						signed_by: adminUser.id,
						status: i === 0 ? "SIGNED" : "PENDING",
					});
				});
			}

			// 17. Website & Blog
			if (!hasScope("cms_websites", u.id)) {
				const slug = u.short.toLowerCase();
				const site = add("cms_websites", { name: u.name, slug, domain: `${slug}.alhikmah.sch.id`, status: "PUBLISHED" });
				const pHome = add("cms_pages", { website_id: site.id, slug: "beranda", title: `Beranda ${u.name}`, status: "PUBLISHED" });
				const pProfil = add("cms_pages", { website_id: site.id, slug: "profil", title: `Profil ${u.name}`, status: "PUBLISHED" });
				add("cms_page_blocks", { page_id: pHome.id, block_type: "HERO", content: { title: u.name, subtitle: `Portal resmi ${u.name}` } });
				add("cms_page_blocks", { page_id: pProfil.id, block_type: "TEXT", content: { body: `${u.name} berada di bawah naungan ${FOUNDATION.name}.` } });
				const cat1 = add("cms_blog_categories", { website_id: site.id, name: "Berita", slug: "berita" });
				const cat2 = add("cms_blog_categories", { website_id: site.id, name: "Pengumuman", slug: "pengumuman" });
				[
					[`Kegiatan Awal Semester ${u.short}`, cat1],
					[`Jadwal Penilaian Akhir ${u.short}`, cat2],
					[`Prestasi Warga ${u.short}`, cat1],
				].forEach(([title, cat], i) => {
					add("cms_blog_posts", {
						website_id: site.id,
						category_id: (cat as Row).id,
						title: String(title),
						slug: `${slug}-artikel-${i + 1}`,
						body: `Informasi resmi kegiatan dan pengumuman dari ${u.name}.`,
						status: "PUBLISHED",
						published_at: at(-i * 4 - 1, 9, 0),
					});
				});
			}

			// 18. Attendance
			if (!hasScope("mod_attendance", u.id) && (studs.length || emps.length)) {
				const days = schoolDays(5);
				for (const d of days) {
					const dt = on(d);
					studs.slice(0, 15).forEach((s) => {
						add("mod_attendance", { person_id: s.person_id ?? s.id, person_type: "STUDENT", attendance_date: dt, method: rng.weighted([["QR", 60], ["RFID", 25], ["MANUAL", 15]] as const), status: rng.weighted([["PRESENT", 88], ["LATE", 6], ["SICK", 3], ["PERMIT", 3]] as const) });
					});
					emps.slice(0, 5).forEach((e) => {
						add("mod_attendance", { person_id: e.person_id ?? e.id, person_type: "GTK", attendance_date: dt, method: "FINGERPRINT", status: rng.weighted([["PRESENT", 92], ["LATE", 5], ["LEAVE", 3]] as const) });
					});
				}
			}

			// 19. Library
			if (!hasScope("lib_catalog_books", u.id)) {
				const titles = unitBookTitles(u);
				const copies: Row[] = [];
				titles.forEach(([title, author], i) => {
					const b = add("lib_catalog_books", { title, author, isbn: `978-602-${rng.digits(6)}-${i}` });
					copies.push(add("lib_book_copies", { book_id: b.id, barcode: `${u.code}-BK-${String(i * 2 + 1).padStart(4, "0")}`, status: "AVAILABLE" }));
					copies.push(add("lib_book_copies", { book_id: b.id, barcode: `${u.code}-BK-${String(i * 2 + 2).padStart(4, "0")}`, status: i === 0 ? "BORROWED" : "AVAILABLE" }));
				});
				studs.slice(0, 3).forEach((s, i) => {
					add("lib_circulations", { copy_id: (copies[i] as Row).id, student_id: s.id, due_on: on(7 - i * 4), returned_at: i === 2 ? at(-1, 13, 0) : null });
				});
				const e1 = add("lib_ebooks", { title: `E-Modul Pengantar ${u.short}`, format: "PDF", file_key: `ebooks/${u.code.toLowerCase()}-1.pdf` });
				const e2 = add("lib_ebooks", { title: `Panduan Akademik ${u.short}`, format: "EPUB", file_key: `ebooks/${u.code.toLowerCase()}-2.epub` });
				studs.slice(0, 3).forEach((s, i) => add("lib_ebook_read_logs", { ebook_id: i % 2 === 0 ? e1.id : e2.id, student_id: s.id }));
			}

			// 20. CBT
			if (!hasScope("cbt_question_banks", u.id) && firstGroup && studs.length) {
				const subj = subjects[0] ?? "Umum";
				const bank = add("cbt_question_banks", { name: `Bank Soal ${subj} ${u.short}`, subject: subj });
				for (let i = 0; i < 4; i++) {
					add("cbt_questions", { bank_id: bank.id, question_type: i === 3 ? "ESSAY" : "SINGLE_CHOICE", prompt: `Soal latihan ${subj} nomor ${i + 1} (${u.short}).` });
				}
				const exam = add("cbt_exams", { bank_id: bank.id, title: `Evaluasi ${subj} ${u.short}`, starts_at: at(0, 8, 0), ends_at: at(1, 12, 0), duration_minutes: 60, token: `${u.code.slice(0, 3)}26A` });
				const sess = add("cbt_exam_sessions", { exam_id: exam.id, study_group_id: firstGroup.id });
				const attempts = studs.slice(0, 6).map((s) =>
					add("cbt_student_attempts", { session_id: sess.id, student_id: s.id, score: rng.int(65, 98), status: "SUBMITTED" }),
				);
				if (attempts[0]) {
					add("cbt_anti_cheat_events", { attempt_id: attempts[0].id, event_type: "TAB_SWITCH", detail: "Pindah tab terdeteksi 1 kali." });
				}
				add("cbt_proctor_reports", { session_id: sess.id, notes: `Sesi ujian ${u.short} berjalan tertib dan lancar.` });
			}

			// 21. E-Learning / LMS
			if (!hasScope("lms_courses", u.id) && firstGroup && studs.length) {
				subjects.slice(0, 2).forEach((subj, i) => {
					const g = groups[i % groups.length] as Row;
					const c = add("lms_courses", { study_group_id: g.id, subject: subj, title: `${subj} — ${String(g.name)}` });
					add("lms_lessons", { course_id: c.id, title: `Materi 1: Pengantar ${subj}` });
					add("lms_lessons", { course_id: c.id, title: `Materi 2: Pendalaman ${subj}` });
					const asg = add("lms_assignments", { course_id: c.id, title: `Tugas 1: Latihan ${subj}` });
					add("lms_class_announcements", { course_id: c.id, title: `Pengumuman ${subj}`, body: `Mohon selesaikan tugas minggu ini tepat waktu.` });
					add("lms_quizzes", { course_id: c.id, title: `Kuis Singkat ${subj}` });
					studs.slice(0, 8).forEach((s, idx) => {
						add("lms_enrollments", { course_id: c.id, student_id: s.id });
						if (idx < 6) add("lms_submissions", { assignment_id: asg.id, student_id: s.id, score: rng.int(72, 96), status: idx < 4 ? "GRADED" : "SUBMITTED" });
					});
				});
			}

			// 22. Academic: Report Periods, Templates, Cards, Dispensations, Substitutions, Remedial
			if (!hasScope("rpt_report_periods", u.id)) {
				REPORT_TYPE_LIST.forEach(([report_type, name, semester, fill_starts_on, fill_ends_on], i) => {
					add("rpt_report_periods", {
						name: `${name} (${u.short})`,
						report_type,
						period_id: period.id,
						semester,
						fill_starts_on,
						fill_ends_on,
						status: i < 4 ? "COMPLETED" : i < 8 ? "ACTIVE" : "DRAFT",
						description: `Periode pengisian ${name.toLowerCase()} untuk ${u.name}.`,
					});
				});
			}
			let rptTpl = rows("rpt_templates").find((t) => t.scope_id === u.id);
			if (!rptTpl) {
				const fmt = u.category === "HIGHER_ED" ? "HIGHER_ED_KHS" : u.category === "NON_FORMAL" ? "COURSE_PROGRESS" : u.category === "PESANTREN" ? "PESANTREN_TAHFIDZ" : "ACADEMIC";
				rptTpl = add("rpt_templates", { name: `Templat Rapor ${u.short}`, format: fmt });
			}
			let unitCards = rows("rpt_cards").filter((c) => c.scope_id === u.id);
			if (!unitCards.length && studs.length) {
				unitCards = studs.slice(0, 6).map((s) =>
					add("rpt_cards", { period_id: period.id, student_id: s.id, template_id: rptTpl.id, status: "PUBLISHED" }),
				);
			}
			if (!hasScope("rpt_dispensations", u.id) && unitCards[0]) {
				add("rpt_dispensations", { card_id: unitCards[0].id, reason: "Penyesuaian administrasi semester berjalan." });
			}
			if (!hasScope("edu_schedule_substitutions", u.id) && emps.length > 1) {
				const scheds = rows("edu_schedules").filter((sc) => sc.scope_id === u.id);
				if (scheds[0]) {
					add("edu_schedule_substitutions", { schedule_id: scheds[0].id, substitute_employee_id: (emps[1] as Row).id, substitute_date: on(-1), reason: "Pengajar berhalangan hadir" });
				}
			}
			if (!hasScope("grd_remedial_logs", u.id)) {
				const compIds = new Set(rows("grd_components").filter((c) => c.scope_id === u.id).map((c) => c.id));
				const lowScores = rows("grd_scores").filter((sc) => compIds.has(String(sc.component_id)) && typeof sc.score === "number" && Number(sc.score) < 75).slice(0, 4);
				for (const sc of lowScores) {
					add("grd_remedial_logs", { score_id: sc.id, previous_score: Number(sc.score), new_score: Math.min(100, Number(sc.score) + 12) });
				}
			}

			// 23. Counseling (allowed: SMA, SMP, Pondok, PDF, SPM, MDT, STAI)
			if (u.category !== "NON_FORMAL" && studs.length) {
				if (!hasScope("bk_cases", u.id)) {
					studs.slice(0, 2).forEach((s, i) => {
						add("bk_cases", { student_id: s.id, summary: i === 0 ? "Pendampingan penyesuaian belajar" : "Konseling motivasi & kedisiplinan", status: i === 0 ? "OPEN" : "RESOLVED" });
					});
				}
				if (!hasScope("bk_sessions", u.id)) {
					add("bk_sessions", { student_id: (studs[0] as Row).id, notes: "Diskusi rencana belajar mingguan.", held_at: at(-2, 10, 0) });
					add("bk_home_visits", { student_id: (studs[1] ?? studs[0] as Row).id, visited_on: on(-7), findings: "Lingkungan rumah mendukung; koordinasi wali berjalan baik." });
					add("bk_interest_assessments", { student_id: (studs[0] as Row).id, instrument: "RIASEC", assessed_on: on(-15), summary: "Dominan Investigatif–Sosial", status: "ANALYZED" });
					add("bk_parent_summons", { student_id: (studs[0] as Row).id, level: "CALL", reason: "Koordinasi pendampingan belajar bersama wali." });
					add("bk_programs", { name: `Program BK Semester Ganjil (${u.short})`, kind: "SEMESTERAN", component: "LAYANAN_DASAR", field: "BELAJAR", objective: "Meningkatkan kesiapan belajar peserta didik." });
					if (firstGroup) {
						add("bk_classical_services", { study_group_id: firstGroup.id, held_on: on(-5), topic: "Manajemen Waktu & Etika Belajar", method: "DISKUSI" });
					}
					add("bk_referrals", { student_id: (studs[0] as Row).id, kind: "WALI_KELAS", referred_to: "Wali Kelas / Musyrif", reason: "Pemantauan kehadiran rutin.", referred_on: on(-6) });
					add("bk_anecdotal_notes", { student_id: (studs[0] as Row).id, observed_on: on(-3), situation: "Diskusi kelas", behavior: "Aktif membantu teman memahami materi." });
					add("bk_behavior_contracts", { student_id: (studs[1] ?? studs[0] as Row).id, agreed_on: on(-4), commitments: "Hadir tepat waktu dan menyelesaikan tugas rutin." });
					add("bk_requests", { student_id: (studs[0] as Row).id, requested_by: "SISWA", topic: "BELAJAR", description: "Ingin berkonsultasi tentang strategi belajar efektif." });
				}
			}

			// 24. Industry (allowed: SMA, SMP, LKP)
			if ((u.category === "FORMAL" || u.category === "NON_FORMAL") && !hasScope("ind_partners_dudi", u.id) && studs.length) {
				const p1 = add("ind_partners_dudi", { name: u.category === "NON_FORMAL" ? "CV Kreasi Digital Bandung" : "PT Nusantara Teknologi", sector: "Teknologi & Informasi" });
				add("ind_partners_dudi", { name: "Bank Syariah Al-Hikmah", sector: "Keuangan" });
				add("ind_bkk_jobs", { title: "Staf Administrasi Digital", company: "CV Kreasi Digital Bandung" });
				add("ind_bkk_jobs", { title: "Asisten Operator Komputer", company: "PT Nusantara Teknologi" });
				studs.slice(0, 2).forEach((s, i) => {
					const plc = add("ind_pkl_placements", { partner_id: p1.id, student_id: s.id, starts_on: on(-20), ends_on: on(40), mentor_name: i === 0 ? "Budi Santoso" : "Dewi Lestari" });
					add("ind_pkl_daily_journals", { placement_id: plc.id, journal_date: on(-1), activity: "Mengikuti orientasi dan praktik administrasi harian.", validation_token: `PKL-${u.code}-${i + 1}` });
				});
			}

			// 25. Student Affairs (allowed: SMA, SMP, Pondok, PDF, SPM, MDT, STAI)
			if (u.category !== "NON_FORMAL" && studs.length) {
				if (!hasScope("saf_student_orgs", u.id)) {
					add("saf_student_orgs", { name: u.category === "HIGHER_ED" ? "Senat Mahasiswa" : u.category === "PESANTREN" || u.category === "DINIYAH" ? `OPPM ${u.short}` : `OSIS ${u.short}`, org_type: u.category === "HIGHER_ED" ? "BEM" : u.category === "PESANTREN" || u.category === "DINIYAH" ? "OPPM" : "OSIS", period_label: "2026/2027" });
				}
				if (!hasScope("saf_extracurriculars", u.id)) {
					const exs = u.category === "DINIYAH" || u.category === "PESANTREN" ? ["Hadrah", "Kaligrafi"] : u.category === "HIGHER_ED" ? ["LPM Jurnalistik", "UKM Dakwah"] : ["Pramuka", "Rohis"];
					for (const name of exs) add("saf_extracurriculars", { name });
				}
				if (!hasScope("saf_discipline_points", u.id)) {
					studs.slice(0, 3).forEach((s, i) => {
						add("saf_discipline_points", { student_id: s.id, points: i === 0 ? 10 : -5, category: i === 0 ? "PRESTASI" : "KEDISIPLINAN" });
					});
					add("saf_warning_letters", { student_id: (studs[1] ?? studs[0] as Row).id, level: "SP1", reason: "Peringatan keterlambatan berulang." });
				}
				if (!hasScope("saf_evote_elections", u.id)) {
					const el = add("saf_evote_elections", { title: `Pemilihan Ketua Organisasi ${u.short} 2026`, starts_at: at(0, 7, 0), ends_at: at(0, 15, 0) });
					studs.slice(0, 8).forEach((s, i) => {
						add("saf_evote_voter_roll", { election_id: el.id, student_id: s.id });
						if (i < 6) add("saf_evote_ballots", { election_id: el.id, candidate_ref: i % 2 === 0 ? "Kandidat 1" : "Kandidat 2" });
					});
				}
			}

			// 26. Teaching Modules (allowed: SMA, SMP, Pondok, PDF, SPM, MDT)
			if (u.category !== "HIGHER_ED" && u.category !== "NON_FORMAL" && !hasScope("cur_teaching_modules", u.id) && firstGroup) {
				subjects.slice(0, 2).forEach((subj) => {
					add("cur_teaching_modules", { study_group_id: firstGroup.id, subject: subj, title: `Modul Ajar ${subj} — Semester Ganjil (${u.short})` });
				});
			}

			// 27. Announcements (stai, lkp)
			if (!hasScope("core_announcements", u.id)) {
				add("core_announcements", { title: `Informasi Akhir Semester ${u.short}`, body: `Jadwal evaluasi dan pengumuman resmi untuk warga ${u.name}.`, audience: "SEMUA", pinned: true, published_at: at(-2, 9, 0) });
				add("core_announcements", { title: `Pengumpulan Administrasi ${u.short}`, body: `Mohon melengkapi berkas sebelum akhir bulan ini.`, audience: "SISWA", pinned: false, published_at: at(-1, 10, 0) });
			}
		});
	}
	void past;
	void UNITS;
}
