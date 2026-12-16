<script lang="ts">
	// Laporan bulanan BK: rekap layanan (klasikal, individu, kelompok, konsultasi, mediasi, kunjungan rumah,
	// rujukan), per bidang (pribadi/sosial/belajar/karier), per rombel, dan kepuasan — siap cetak.
	import { enumLabel } from "../../core/labels";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import BarChart from "../../ui/BarChart.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	const MONTHS = ["2026-10", "2026-11", "2026-12"];
	let month = $state("2026-12");
	const label = (m: string) => new Date(`${m}-01T00:00:00Z`).toLocaleDateString("id-ID", { month: "long", year: "numeric", timeZone: "UTC" });

	const query = createQuery(() => {
		if (!demo.can("COUNSELING_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin COUNSELING_READ.");
		const inMonth = (v: unknown) => String(v ?? "").startsWith(month);
		const sessions = scoped("bk_sessions", (s) => s.status === "DONE" && inMonth(s.scheduled_at));
		const classical = scoped("bk_classical_services", (c) => c.status === "DONE" && inMonth(c.held_on));
		const visits = scoped("bk_home_visits", (v) => inMonth(v.visited_on));
		const referrals = scoped("bk_referrals", (r) => inMonth(r.referred_on));
		const summons = scoped("bk_parent_summons", (p) => inMonth(p.issued_on));
		const byKind = ["INDIVIDU", "KELOMPOK", "KONSULTASI", "MEDIASI", "KONFERENSI_KASUS"].map((k) => ({ label: enumLabel(k), value: sessions.filter((s) => s.kind === k).length }));
		const byField = ["PRIBADI", "SOSIAL", "BELAJAR", "KARIR"].map((f) => ({ label: enumLabel(f), value: sessions.filter((s) => s.field === f).length + classical.filter((c) => db.get("bk_programs", c.program_id)?.field === f).length }));
		return { sessions, classical, visits, referrals, summons, byKind, byField };
	});
</script>

<PageHeader title={view.label} description="Rekap layanan bimbingan dan konseling per bulan untuk kepala sekolah dan pengawas." icon="bar-chart" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}<label class="sr-only" for="bk-month">Bulan</label><select id="bk-month" bind:value={month} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm">{#each MONTHS as m (m)}<option value={m}>{label(m)}</option>{/each}</select><Button icon="printer" onclick={() => window.print()}>Cetak laporan</Button>{/snippet}
</PageHeader>

<QueryView {query} skeleton="stats">
	{#snippet children(d)}
		<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
			<StatCard label="Konseling & konsultasi" value={String(d.sessions.length)} icon="heart" />
			<StatCard label="Layanan klasikal" value={String(d.classical.length)} icon="users" />
			<StatCard label="Kunjungan rumah" value={String(d.visits.length)} icon="home" />
			<StatCard label="Alih tangan kasus" value={String(d.referrals.length)} icon="send" />
			<StatCard label="Panggilan orang tua" value={String(d.summons.length)} icon="megaphone" />
		</div>
		<div class="mt-4 grid gap-4 lg:grid-cols-2">
			<section class="rounded-lg border border-slate-200 bg-white p-4"><h2 class="mb-3 text-sm font-semibold">Jenis layanan responsif</h2><BarChart data={d.byKind} title="Jenis layanan {label(month)}" horizontal /></section>
			<section class="rounded-lg border border-slate-200 bg-white p-4"><h2 class="mb-3 text-sm font-semibold">Bidang layanan</h2><BarChart data={d.byField} title="Bidang layanan {label(month)}" horizontal /></section>
		</div>
		<section class="mt-4 rounded-lg border border-slate-200 bg-white p-4">
			<h2 class="text-sm font-semibold">Layanan klasikal {label(month)}</h2>
			<ul class="mt-2 divide-y divide-slate-100 text-sm">{#each d.classical as c (c.id)}<li class="py-2"><span class="font-medium">{c.topic}</span><span class="block text-xs text-slate-500">{enumLabel(c.method)} · {c.evaluation_result ?? "Belum dievaluasi"}</span></li>{:else}<li class="py-2 text-slate-500">Tidak ada layanan klasikal bulan ini.</li>{/each}</ul>
		</section>
		<p class="mt-3 text-xs text-slate-500">Identitas peserta didik tidak dicantumkan dalam laporan agregat (asas kerahasiaan BK).</p>
	{/snippet}
</QueryView>
