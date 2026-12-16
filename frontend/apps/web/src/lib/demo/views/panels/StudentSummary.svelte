<script lang="ts">
	// Profil 360° peserta didik (satu NIK → data lintas modul), dibatasi izin peran.
	import { rupiah } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { walletOf } from "../../data/scope";
	import { refLabel } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import PersonDocuments from "../../widgets/PersonDocuments.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	const att = $derived(db.where("mod_attendance", (a) => a.person_id === row.id));
	const pendingEnrollment = $derived(row.enrollment_verified_at ? null : db.first("mod_approval_requests", (r) => r.entity_id === row.id && r.module_code === "students" && r.status === "PENDING"));
	const pct = $derived(att.length ? Math.round((att.filter((a) => a.status === "PRESENT" || a.status === "LATE").length / att.length) * 100) : 0);
	const unpaid = $derived(db.where("mod_invoices", (i) => i.student_id === row.id && (i.status === "UNPAID" || i.status === "PARTIAL")));
	const wallet = $derived(walletOf(row.id));
	const points = $derived(db.where("saf_discipline_points", (p) => p.student_id === row.id).reduce((s, p) => s + Number(p.points), 0));
	const loans = $derived(db.count("lib_circulations", (c) => c.student_id === row.id && c.status !== "RETURNED"));
	const guardians = $derived(db.where("core_guardianships", (g) => g.student_id === row.id));
	const dorm = $derived(db.first("edu_dorm_placements", (p) => p.student_id === row.id && p.status === "ACTIVE"));
</script>

<div class="space-y-4">
	{#if pendingEnrollment}
		<p class="rounded-md border border-amber-200 bg-amber-50 px-3 py-2 text-sm text-amber-900"><StatusBadge value="PENDING" /> Pendaftaran menunggu verifikasi Kepala Sekolah; notifikasi sudah dikirim ke akun Kepala.</p>
	{:else if row.enrollment_verified_at}
		<p class="text-xs text-slate-500"><StatusBadge value="VERIFIED" /> Pendaftaran diverifikasi.</p>
	{/if}
	<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
		<StatCard label="Kehadiran (12 hari)" value="{pct}%" icon="clock" tone={pct >= 90 ? "success" : "warning"} />
		{#if demo.can("FINANCE_READ")}<StatCard label="Tunggakan" value={rupiah(unpaid.reduce((s, i) => s + Number(i.total_minor) - Number(i.paid_minor), 0))} hint="{unpaid.length} tagihan" icon="receipt" tone={unpaid.length ? "warning" : "success"} />{/if}
		{#if demo.can("FINANCE_READ") && wallet}<StatCard label="Saldo dompet" value={rupiah(wallet.balance_minor)} icon="wallet" />{/if}
		<StatCard label="Poin disiplin" value={String(points)} icon="flag" tone={points >= 50 ? "danger" : points >= 25 ? "warning" : "neutral"} />
		<StatCard label="Pinjaman buku aktif" value={String(loans)} icon="library" />
		{#if dorm}<StatCard label="Asrama" value={refLabel("edu_dormitories", dorm.dormitory_id)} hint={String(dorm.room)} icon="home" />{/if}
	</div>
	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<h3 class="text-sm font-semibold">Wali (terhubung lewat NIK)</h3>
		<ul class="mt-2 divide-y divide-slate-100 text-sm">{#each guardians as g (g.id)}{@const p = db.get("core_persons", g.guardian_person_id)}<li class="flex justify-between py-2"><span>{p?.full_name} <span class="text-xs text-slate-500">· {g.relation}</span></span><span class="text-xs text-slate-500">{p?.phone}</span></li>{:else}<li class="py-2 text-slate-500">Belum ada wali terhubung.</li>{/each}</ul>
		{#if demo.can("COUNSELING_READ")}<p class="mt-3 text-xs text-slate-500">Kasus BK aktif: {db.count("bk_cases", (c) => c.student_id === row.id && c.status !== "CLOSED")} (detail hanya untuk konselor).</p>{/if}
	</section>
	{#if row.person_id}<PersonDocuments personId={String(row.person_id)} />{/if}
</div>
