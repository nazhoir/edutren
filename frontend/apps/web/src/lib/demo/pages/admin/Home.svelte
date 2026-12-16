<script lang="ts">
	// Beranda panel admin menurut lembaga aktif dan peran: fungsi peran (tugas & batasan), antrean kerja yang
	// menunggu tindakan peran ini, angka lembaga, grafik, dan (tampilan yayasan) ringkasan per lembaga.
	import { addDays, DEMO_TODAY, dayDateId, isoDate, num, rupiah, rupiahShort } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import { roleByCode } from "../../core/permissions";
	import type { Permission, Row, Tone } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { inUnit, scoped } from "../../data/scope";
	import { titleOf } from "../../data/titles";
	import { ALL_UNITS, UNITS } from "../../data/units";
	import { moduleAvailableIn, moduleByCode, viewAvailableIn, viewOf } from "../../modules/registry";
	import { demo } from "../../state/demo.svelte";
	import { createQuery } from "../../state/query.svelte";
	import BarChart from "../../ui/BarChart.svelte";
	import Button from "../../ui/Button.svelte";
	import DonutChart from "../../ui/DonutChart.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Timeline from "../../ui/Timeline.svelte";

	interface Task {
		module: string;
		view: string;
		need: Permission | Permission[];
		icon: string;
		tone: Tone;
		label: string;
		count: () => number;
	}

	const today = isoDate(DEMO_TODAY);
	const soon = isoDate(addDays(DEMO_TODAY, 2));
	const unit = $derived(demo.activeUnitId);
	const role = $derived(roleByCode(demo.adminRole));
	const user = $derived(db.get("core_users", db.persona.adminUserId));
	function allowed(code: string): boolean {
		const m = moduleByCode(code);
		return !!m && demo.isActive(code) && moduleAvailableIn(m, unit) && (!role.modules || role.modules.includes(code));
	}
	const show = (code: string, need?: Permission | Permission[]) => allowed(code) && (!need || demo.can(need));
	/** Layar tujuan ada dan berlaku di lembaga aktif (mis. pendaftar SPMB tidak dipakai LKP). */
	function reachable(code: string, view: string, need?: Permission | Permission[]): boolean {
		const v = viewOf(code, view);
		return show(code, need) && !!v && viewAvailableIn(v, unit) && (!v.read || demo.can(v.read));
	}

	/** Antrean kerja: hanya yang modulnya boleh dibuka peran ini dan izinnya dimiliki. */
	const TASKS: Task[] = [
		{ module: "approvals", view: "kotak-masuk", need: "APPROVE", icon: "inbox", tone: "danger", label: "Persetujuan menunggu keputusan Anda", count: () => scoped("mod_approval_requests", (r) => r.status === "PENDING").length },
		{ module: "letters", view: "ajuan", need: "LETTER_PROCESS", icon: "file-signature", tone: "warning", label: "Ajuan surat dari siswa/wali/guru belum selesai", count: () => scoped("ltr_requests", (r) => r.status === "SUBMITTED" || r.status === "PROCESSING").length },
		{ module: "letters", view: "surat-masuk", need: "LETTER_PROCESS", icon: "mail", tone: "info", label: "Surat masuk belum didisposisi", count: () => scoped("ltr_incoming", (r) => r.status === "NEW").length },
		{ module: "letters", view: "disposisi", need: "LETTER_PROCESS", icon: "clock", tone: "warning", label: "Disposisi jatuh tempo ≤ 2 hari", count: () => scoped("ltr_dispositions", (r) => r.status !== "DONE" && !!r.due_on && String(r.due_on) <= soon).length },
		{ module: "students", view: "pindah-lembaga", need: "ACADEMIC_WRITE", icon: "repeat", tone: "info", label: "Mutasi/pindah lembaga sedang diproses", count: () => scoped("stu_transfers", (r) => r.status === "SUBMITTED" || r.status === "APPROVED").length },
		{ module: "students", view: "ppdb-pendaftar", need: "ACADEMIC_WRITE", icon: "user-plus", tone: "info", label: "Pendaftar baru perlu diverifikasi", count: () => scoped("ppdb_applications", (r) => r.status === "SUBMITTED").length },
		{ module: "academic", view: "kenaikan", need: "APPROVE", icon: "award", tone: "warning", label: "Usulan kenaikan/kelulusan menunggu keputusan", count: () => scoped("edu_promotion_batches", (r) => r.status === "SUBMITTED").length },
		{ module: "academic", view: "kenaikan", need: "ACADEMIC_WRITE", icon: "award", tone: "info", label: "Kenaikan kelas masih draf", count: () => scoped("edu_promotion_batches", (r) => r.status === "DRAFT").length },
		{ module: "academic", view: "krs", need: "ACADEMIC_READ", icon: "clipboard-check", tone: "info", label: "KRS menunggu persetujuan dosen PA", count: () => scoped("pt_krs_entries", (r) => r.status === "SUBMITTED").length },
		{ module: "pddikti_connector", view: "job", need: "ACADEMIC_WRITE", icon: "refresh", tone: "danger", label: "Job sinkron PDDIKTI gagal", count: () => scoped("pddikti_sync_jobs", (r) => r.status === "FAILED").length },
		{ module: "invoicing", view: "tagihan", need: "FINANCE_READ", icon: "receipt", tone: "warning", label: "Tagihan lewat jatuh tempo", count: () => scoped("mod_invoices", (r) => (r.status === "UNPAID" || r.status === "PARTIAL") && String(r.due_on) < today).length },
		{ module: "expenses", view: "klaim", need: "FINANCE_WRITE", icon: "wallet", tone: "warning", label: "Klaim disetujui belum dibayar", count: () => scoped("mod_expense_claims", (r) => r.status === "APPROVED").length },
		{ module: "pos", view: "shift", need: "FINANCE_WRITE", icon: "check-circle", tone: "warning", label: "Setoran shift kasir menunggu verifikasi", count: () => scoped("pos_shifts", (r) => r.status === "DEPOSITED").length },
		{ module: "pos", view: "shift", need: "STORE_SELL", icon: "door", tone: "warning", label: "Shift ditutup belum disetor ke bendahara", count: () => scoped("pos_shifts", (r) => r.status === "CLOSED").length },
		{ module: "pos", view: "stok", need: "STORE_MANAGE", icon: "package", tone: "danger", label: "Produk toko di bawah stok minimum", count: () => scoped("pos_products", (r) => r.status === "ACTIVE" && Number(r.stock_qty) <= Number(r.min_stock)).length },
		{ module: "pos", view: "pembelian", need: "STORE_MANAGE", icon: "warehouse", tone: "info", label: "Pembelian ke pemasok belum diterima", count: () => scoped("pos_purchases", (r) => r.status === "ORDERED").length },
		{ module: "boarding", view: "izin", need: "ACADEMIC_WRITE", icon: "door", tone: "warning", label: "Izin santri menunggu persetujuan", count: () => scoped("edu_leave_permits", (r) => r.status === "REQUESTED").length },
		{ module: "boarding", view: "sambang", need: "ACADEMIC_WRITE", icon: "calendar", tone: "info", label: "Sambang terjadwal 2 hari ke depan", count: () => scoped("pst_visits", (r) => r.status === "BOOKED" && String(r.visit_on) >= today && String(r.visit_on) <= soon).length },
		{ module: "boarding", view: "pelanggaran", need: "ACADEMIC_WRITE", icon: "flag", tone: "warning", label: "Pelanggaran santri belum ditangani", count: () => scoped("pst_violations", (r) => r.status === "OPEN").length },
		{ module: "boarding", view: "kesehatan", need: "ACADEMIC_WRITE", icon: "heart", tone: "info", label: "Kunjungan Poskestren 7 hari terakhir", count: () => scoped("edu_health_visits", (r) => String(r.visited_at).slice(0, 10) >= isoDate(addDays(DEMO_TODAY, -6))).length },
		{ module: "counseling", view: "permintaan", need: "COUNSELING_WRITE", icon: "message", tone: "warning", label: "Permintaan konseling baru", count: () => scoped("bk_requests", (r) => r.status === "NEW").length },
		{ module: "counseling", view: "kasus", need: "COUNSELING_READ", icon: "heart", tone: "info", label: "Kasus BK aktif", count: () => scoped("bk_cases", (r) => r.status !== "CLOSED").length },
		{ module: "library", view: "sirkulasi", need: "ACADEMIC_WRITE", icon: "library", tone: "warning", label: "Buku terlambat dikembalikan", count: () => scoped("lib_circulations", (r) => r.status === "OVERDUE").length },
		{ module: "employees", view: "pegawai", need: "HR_WRITE", icon: "file-signature", tone: "info", label: "Pegawai menunggu SK", count: () => scoped("mod_employees", (r) => r.status === "PENDING_SK").length },
		{ module: "employees", view: "mutasi", need: "HR_WRITE", icon: "repeat", tone: "info", label: "Mutasi/penugasan pegawai diproses", count: () => scoped("hr_transfers", (r) => r.status === "SUBMITTED" || r.status === "APPROVED").length },
		{ module: "time_off", view: "permohonan", need: ["HR_WRITE", "APPROVE"], icon: "calendar-off", tone: "info", label: "Permohonan cuti menunggu", count: () => scoped("mod_leave_requests", (r) => r.status === "PENDING").length },
		{ module: "assets", view: "tiket", need: "ASSET_MANAGE", icon: "wrench", tone: "info", label: "Tiket perbaikan belum selesai", count: () => scoped("mod_asset_tickets", (r) => r.status !== "CLOSED").length },
		{ module: "inventory", view: "stok", need: "ASSET_MANAGE", icon: "box", tone: "warning", label: "Barang gudang stok habis", count: () => scoped("mod_inventory_stock", (r) => Number(r.quantity) === 0).length },
		{ module: "blog", view: "artikel", need: "CONTENT_PUBLISH", icon: "megaphone", tone: "info", label: "Artikel masih draf", count: () => scoped("cms_blog_posts", (r) => r.status === "DRAFT").length },
	];
	const TONE_RANK: Record<string, number> = { danger: 0, warning: 1, info: 2 };

	const query = createQuery(() => {
		const tasks = TASKS.filter((t) => reachable(t.module, t.view, t.need))
			.map((t) => ({ ...t, n: t.count() }))
			.filter((t) => t.n > 0)
			.sort((a, b) => (TONE_RANK[a.tone] ?? 3) - (TONE_RANK[b.tone] ?? 3) || b.n - a.n);
		const students = scoped("mod_students");
		const outstanding = scoped("mod_invoices", (i) => i.status === "UNPAID" || i.status === "PARTIAL");
		const att = scoped("mod_attendance", (a) => a.person_type === "STUDENT" && a.attendance_date === today);
		const present = att.filter((a) => a.status === "PRESENT" || a.status === "LATE").length;
		const paidByMonth = ["2026-10", "2026-11", "2026-12"].map((m, i) => ({ label: ["Okt", "Nov", "Des"][i] as string, value: scoped("mod_invoice_payments", (p) => String(p.paid_at).slice(0, 7) === m).reduce((s, p) => s + Number(p.amount_minor), 0) }));
		const days: { label: string; value: number }[] = [];
		for (let d = -11; d <= 0; d++) {
			const date = addDays(DEMO_TODAY, d);
			const iso = isoDate(date);
			const rows = scoped("mod_attendance", (a) => a.person_type === "STUDENT" && a.attendance_date === iso);
			if (rows.length) days.push({ label: `${Number(iso.slice(8))}/${Number(iso.slice(5, 7))}`, value: Math.round((rows.filter((a) => a.status === "PRESENT" || a.status === "LATE").length / rows.length) * 100) });
		}
		const dec = outstanding.concat(scoped("mod_invoices", (i) => i.status === "PAID")).filter((i) => String(i.due_on ?? "").slice(0, 7) === "2026-12");
		const perUnit = UNITS.map((u) => {
			const own = (table: string, pred: (r: Row) => boolean) => db.where(table, (r) => inUnit(table, r, u.id) && pred(r));
			const owed = own("mod_invoices", (i) => i.status === "UNPAID" || i.status === "PARTIAL");
			return { u, students: own("mod_students", (s) => s.status === "ACTIVE").length, employees: own("mod_employees", (e) => e.status === "ACTIVE").length, owed: owed.reduce((s, i) => s + Number(i.total_minor) - Number(i.paid_minor ?? 0), 0), pending: own("mod_approval_requests", (r) => r.status === "PENDING").length };
		});
		return {
			tasks,
			activeStudents: students.filter((s) => s.status === "ACTIVE").length,
			totalStudents: students.length,
			activeEmployees: scoped("mod_employees", (e) => e.status === "ACTIVE").length,
			outstandingMinor: outstanding.reduce((s, i) => s + Number(i.total_minor) - Number(i.paid_minor ?? 0), 0),
			outstandingCount: outstanding.length,
			pending: scoped("mod_approval_requests", (r) => r.status === "PENDING"),
			attendancePct: att.length ? Math.round((present / att.length) * 100) : null,
			walletLiability: scoped("mod_wallets").reduce((s, w) => s + Number(w.balance_minor), 0),
			ppdbNew: scoped("ppdb_applications", (a) => a.status === "SUBMITTED").length,
			paidByMonth,
			days,
			decStatus: ["PAID", "PARTIAL", "UNPAID"].map((s) => ({ s, n: dec.filter((i) => i.status === s).length })),
			perUnit,
		};
	});

	function openUnit(id: string) {
		demo.unitId = id;
		demo.persist();
	}
</script>

<PageHeader title="Assalamu'alaikum, {String(user?.display_name ?? '').split(',')[0]}" description="{dayDateId(DEMO_TODAY)} · {demo.roleLabel} · {demo.unitName}">
	{#snippet actions()}
		{#if show("invoicing", "FINANCE_WRITE")}<Button icon="layers" href="/demo/admin/modules/invoicing/tagihan-massal">Tagihan massal</Button>{/if}
		{#if show("pos", "STORE_SELL")}<Button variant="primary" icon="cart" href="/demo/admin/modules/pos/kasir">Buka kasir</Button>{/if}
		{#if show("students", "ACADEMIC_WRITE") && unit !== ALL_UNITS}<Button variant="primary" icon="plus" href="/demo/admin/modules/students/siswa/baru">Tambah {demo.terms.student.toLowerCase()}</Button>{/if}
	{/snippet}
</PageHeader>

<QueryView {query} skeleton="stats">
	{#snippet children(d)}
		<div class="grid gap-4 lg:grid-cols-3">
			<section class="rounded-lg border border-slate-200 bg-white p-4 lg:col-span-1">
				<p class="text-xs font-medium tracking-wide text-slate-500 uppercase">Peran Anda</p>
				<h2 class="mt-0.5 text-base font-semibold">{role.label}</h2>
				<p class="mt-1 text-sm text-slate-600">{role.description}</p>
				{#if role.duties?.length}<ul class="mt-3 space-y-1.5 text-sm">{#each role.duties as duty (duty)}<li class="flex gap-2"><Icon name="check" size={16} class="mt-0.5 shrink-0 text-emerald-600" />{duty}</li>{/each}</ul>{/if}
				{#if role.limits?.length}<ul class="mt-2 space-y-1.5 text-sm text-slate-600">{#each role.limits as limit (limit)}<li class="flex gap-2"><Icon name="lock" size={16} class="mt-0.5 shrink-0 text-slate-400" />{limit}</li>{/each}</ul>{/if}
				{#if role.modules}<div class="mt-3 flex flex-wrap gap-1.5">{#each role.modules.filter((m) => allowed(m)) as m (m)}<a href="/demo/admin/modules/{m}" class="rounded-full border border-slate-200 bg-slate-50 px-2.5 py-1 text-xs text-slate-700 hover:bg-white">{moduleByCode(m)?.label ?? m}</a>{/each}</div>{/if}
			</section>
			<section class="rounded-lg border border-slate-200 bg-white p-4 lg:col-span-2">
				<div class="flex items-center justify-between gap-2"><h2 class="text-sm font-semibold">Antrean kerja</h2><span class="text-xs text-slate-500">{d.tasks.length} jenis pekerjaan</span></div>
				{#if d.tasks.length}
					<ul class="mt-3 grid gap-2 sm:grid-cols-2">
						{#each d.tasks as t (`${t.module}/${t.view}/${t.label}`)}
							<li><a href="/demo/admin/modules/{t.module}/{t.view}" class="flex items-center gap-3 rounded-md border border-slate-200 p-2.5 text-sm hover:bg-slate-50"><span class="grid size-9 shrink-0 place-items-center rounded-md {t.tone === 'danger' ? 'bg-rose-50 text-rose-700' : t.tone === 'warning' ? 'bg-amber-50 text-amber-800' : 'bg-sky-50 text-sky-800'}"><Icon name={t.icon} size={17} /></span><span class="min-w-0 flex-1">{t.label}</span><span class="text-base font-semibold tabular-nums">{t.n}</span></a></li>
						{/each}
					</ul>
				{:else}
					<p class="mt-3 rounded-md bg-emerald-50 p-3 text-sm text-emerald-800">Tidak ada pekerjaan tertunda untuk peran ini di {demo.unitName}.</p>
				{/if}
			</section>
		</div>

		{#if unit === ALL_UNITS}
			<section class="mt-5 rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Ringkasan per lembaga</h2>
				<div class="mt-2 overflow-x-auto">
					<table class="w-full min-w-[640px] text-sm">
						<thead class="text-left text-xs text-slate-600"><tr><th class="py-2 pr-2">Lembaga</th><th class="px-2 py-2 text-right">Peserta didik aktif</th><th class="px-2 py-2 text-right">Pegawai aktif</th><th class="px-2 py-2 text-right">Piutang</th><th class="px-2 py-2 text-right">Persetujuan</th><th class="py-2 pl-2"><span class="sr-only">Aksi</span></th></tr></thead>
						<tbody>
							{#each d.perUnit as r (r.u.id)}
								<tr class="border-t border-slate-100"><td class="py-2 pr-2"><span class="font-medium">{r.u.name}</span><span class="block text-xs text-slate-500">{r.u.level} · {r.u.governance === "MANAGED" ? "dikelola yayasan" : "afiliasi"}</span></td><td class="px-2 py-2 text-right tabular-nums">{num(r.students)}</td><td class="px-2 py-2 text-right tabular-nums">{num(r.employees)}</td><td class="px-2 py-2 text-right tabular-nums">{rupiahShort(r.owed)}</td><td class="px-2 py-2 text-right tabular-nums">{r.pending}</td><td class="py-2 pl-2 text-right"><Button size="sm" onclick={() => openUnit(r.u.id)}>Buka</Button></td></tr>
							{/each}
						</tbody>
					</table>
				</div>
			</section>
		{/if}

		<div class="mt-5 grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
			{#if reachable("students", "siswa")}<StatCard label="{demo.terms.student} aktif" value={num(d.activeStudents)} icon="graduation" tone="accent" href="/demo/admin/modules/students/siswa" hint="dari {num(d.totalStudents)} terdaftar" />{/if}
			{#if reachable("employees", "pegawai", "HR_READ")}<StatCard label="Pegawai aktif" value={num(d.activeEmployees)} icon="users" tone="info" href="/demo/admin/modules/employees/pegawai" />{/if}
			{#if show("invoicing", "FINANCE_READ")}<StatCard label="Tagihan belum lunas" value={rupiahShort(d.outstandingMinor)} icon="receipt" tone="warning" href="/demo/admin/modules/invoicing/tagihan" hint="{d.outstandingCount} tagihan" />{/if}
			{#if show("approvals", "APPROVE")}<StatCard label="Persetujuan menunggu" value={String(d.pending.length)} icon="inbox" tone={d.pending.length ? "danger" : "success"} href="/demo/admin/modules/approvals/kotak-masuk" />{/if}
			{#if reachable("attendance", "rekap") && d.attendancePct !== null}<StatCard label="Kehadiran hari ini" value="{d.attendancePct}%" icon="clock" tone="success" href="/demo/admin/modules/attendance/rekap" hint={demo.terms.student} />{/if}
			{#if reachable("wallet", "dompet", "FINANCE_READ")}<StatCard label="Dana titipan dompet" value={rupiahShort(d.walletLiability)} icon="wallet" tone="neutral" href="/demo/admin/modules/wallet/dompet" hint="liabilitas" />{/if}
			{#if reachable("students", "ppdb-pendaftar", "ACADEMIC_WRITE")}<StatCard label="Pendaftar baru" value={String(d.ppdbNew)} icon="user-plus" tone="info" href="/demo/admin/modules/students/ppdb-pendaftar" />{/if}
		</div>

		<div class="mt-5 grid gap-4 lg:grid-cols-3">
			{#if show("invoicing", "FINANCE_READ")}
				<section class="rounded-lg border border-slate-200 bg-white p-4 lg:col-span-2">
					<h2 class="text-sm font-semibold text-slate-900">Penerimaan pembayaran tagihan</h2>
					<p class="text-xs text-slate-500">Oktober–Desember 2026 · {demo.unitName}</p>
					<div class="mt-4"><BarChart title="Penerimaan per bulan" data={d.paidByMonth} format={(v) => rupiahShort(v)} /></div>
				</section>
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<h2 class="text-sm font-semibold text-slate-900">Status tagihan Desember</h2>
					<div class="mt-4"><DonutChart title="Status tagihan Desember" center={String(d.decStatus.reduce((s, x) => s + x.n, 0))} centerLabel="tagihan" data={d.decStatus.map((x) => ({ label: enumLabel(x.s), value: x.n, color: x.s === "PAID" ? "#059669" : x.s === "PARTIAL" ? "#f59e0b" : "#e11d48" }))} /></div>
				</section>
			{/if}
			{#if show("attendance") && d.days.length}
				<section class="rounded-lg border border-slate-200 bg-white p-4 lg:col-span-2">
					<h2 class="text-sm font-semibold text-slate-900">Persentase kehadiran {demo.terms.student.toLowerCase()} (12 hari terakhir)</h2>
					<div class="mt-4"><BarChart title="Kehadiran harian" data={d.days} format={(v) => `${v}%`} height={160} /></div>
				</section>
			{/if}
			{#if show("approvals", "APPROVE")}
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<div class="flex items-center justify-between"><h2 class="text-sm font-semibold text-slate-900">Menunggu keputusan Anda</h2><a href="/demo/admin/modules/approvals/kotak-masuk" class="text-sm text-teal-800 hover:underline">Semua</a></div>
					<ul class="mt-3 divide-y divide-slate-100">
						{#each d.pending.slice(0, 5) as r (r.id)}
							<li class="flex items-center gap-3 py-2.5 text-sm"><div class="min-w-0 flex-1"><p class="truncate font-medium text-slate-900">{titleOf("mod_approval_requests", r)}</p><p class="text-xs text-slate-500">{moduleByCode(String(r.module_code))?.label ?? r.module_code} · langkah {r.current_step}</p></div><StatusBadge value={r.status} /></li>
						{:else}
							<li class="py-6 text-center text-sm text-slate-600">Tidak ada permintaan menunggu.</li>
						{/each}
					</ul>
				</section>
			{/if}
		</div>

		{#if demo.can("MANAGE")}
			<section class="mt-5 rounded-lg border border-slate-200 bg-white p-4">
				<div class="flex items-center justify-between"><h2 class="text-sm font-semibold text-slate-900">Aktivitas terbaru</h2><a href="/demo/admin/audit" class="text-sm text-teal-800 hover:underline">Log audit</a></div>
				<div class="mt-3"><Timeline rows={db.all("core_audit_logs")} limit={7} /></div>
			</section>
		{/if}
		{#if show("invoicing", "FINANCE_READ")}<p class="mt-4 text-xs text-slate-500">Total piutang {demo.unitName}: {rupiah(d.outstandingMinor)} · angka dihitung dari data contoh.</p>{/if}
	{/snippet}
</QueryView>
