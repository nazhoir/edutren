<script lang="ts">
	// Beranda BK: permintaan baru (termasuk laporan perundungan anonim), kasus per tingkat, sesi pekan ini,
	// rujukan & kontrak aktif, peserta didik berisiko (poin disiplin, kehadiran, nilai), dan progres program.
	import { dateTimeId } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	const base = $derived(`/demo/admin/modules/${module.code}`);

	const query = createQuery(() => {
		if (!demo.can("COUNSELING_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Data BK rahasia: memerlukan izin COUNSELING_READ.");
		const requests = scoped("bk_requests", (r) => r.status === "NEW");
		const cases = scoped("bk_cases", (c) => c.status !== "CLOSED");
		const sessions = scoped("bk_sessions", (s) => s.status === "SCHEDULED").sort((a, b) => String(a.scheduled_at).localeCompare(String(b.scheduled_at)));
		const students = scoped("mod_students", (s) => s.status === "ACTIVE");
		const risk = students
			.map((s) => {
				const points = db.where("saf_discipline_points", (p) => p.student_id === s.id).reduce((n, p) => n + Number(p.points), 0);
				const att = db.where("mod_attendance", (a) => a.person_id === s.id);
				const absent = att.filter((a) => a.status === "ABSENT").length;
				const low = db.where("grd_scores", (g) => g.student_id === s.id && g.status === "FINAL" && Number(g.score) < 65).length;
				const score = points / 10 + absent * 2 + low;
				return { s, points, absent, low, score };
			})
			.filter((x) => x.score >= 4)
			.sort((a, b) => b.score - a.score)
			.slice(0, 6);
		return { requests, cases, sessions, risk, programs: scoped("bk_programs") };
	});

	function reasons(x: { points: number; absent: number; low: number }): string {
		return [x.points >= 30 ? `${x.points} poin disiplin` : "", x.absent ? `${x.absent} alpa` : "", x.low ? `${x.low} nilai < 65` : ""].filter(Boolean).join(" · ");
	}

	function name(row: Row): string {
		return row.is_anonymous ? "Pelapor anonim" : String(db.get("mod_students", row.student_id)?.full_name ?? "—");
	}
</script>

<PageHeader title={view.label} description="Ringkasan layanan BK lembaga aktif. Data rahasia; setiap pembukaan kasus tercatat di log audit." icon="gauge" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: base }, { label: view.label }]}>
	{#snippet actions()}<Button href="{base}/laporan" icon="bar-chart">Laporan bulanan</Button><Button href="{base}/sesi/baru" variant="primary" icon="plus">Jadwalkan sesi</Button>{/snippet}
</PageHeader>

<QueryView {query} skeleton="stats">
	{#snippet children(d)}
		<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
			<StatCard label="Permintaan baru" value={String(d.requests.length)} icon="inbox" tone={d.requests.length ? "warning" : "neutral"} href="{base}/permintaan" hint="{d.requests.filter((r) => r.urgency === 'SEGERA').length} segera" />
			<StatCard label="Kasus aktif" value={String(d.cases.length)} icon="folder-lock" tone="info" href="{base}/kasus" hint="{d.cases.filter((c) => c.severity === 'HIGH').length} tingkat tinggi" />
			<StatCard label="Sesi terjadwal" value={String(d.sessions.length)} icon="calendar" href="{base}/sesi" />
			<StatCard label="Rujukan berjalan" value={String(scoped("bk_referrals", (r) => r.status === "SENT" || r.status === "ACCEPTED").length)} icon="send" href="{base}/rujukan" />
		</div>
		<div class="mt-4 grid gap-4 lg:grid-cols-2">
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Permintaan menunggu tanggapan</h2>
				<ul class="mt-2 divide-y divide-slate-100">
					{#each d.requests.slice(0, 6) as r (r.id)}
						<li class="flex flex-wrap items-center gap-2 py-2"><span class="min-w-0 flex-1"><a href="{base}/permintaan/{r.id}" class="block truncate text-sm font-medium hover:text-teal-800">{name(r)}</a><span class="block text-xs text-slate-500">{enumLabel(r.topic)} · dari {enumLabel(r.requested_by).toLowerCase()} · {dateTimeId(r.created_at)}</span></span>{#if r.urgency === "SEGERA"}<StatusBadge value="SEGERA" tone="danger" />{/if}</li>
					{:else}<li class="py-3 text-sm text-slate-500">Tidak ada permintaan baru.</li>{/each}
				</ul>
			</section>
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Sesi berikutnya</h2>
				<ul class="mt-2 divide-y divide-slate-100">
					{#each d.sessions.slice(0, 6) as s (s.id)}<li class="flex flex-wrap items-center gap-2 py-2"><span class="min-w-0 flex-1"><a href="{base}/sesi/{s.id}" class="block truncate text-sm font-medium hover:text-teal-800">{db.get("mod_students", s.student_id)?.full_name}</a><span class="block text-xs text-slate-500">{enumLabel(s.kind)} · {s.topic ?? enumLabel(s.field)}</span></span><span class="text-xs text-slate-600">{dateTimeId(s.scheduled_at)}</span></li>{:else}<li class="py-3 text-sm text-slate-500">Belum ada sesi terjadwal.</li>{/each}
				</ul>
			</section>
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Peserta didik perlu perhatian</h2>
				<p class="text-xs text-slate-500">Dihitung dari poin disiplin, alpa, dan nilai di bawah 65 — bukan label, hanya pemicu tindak lanjut.</p>
				<ul class="mt-2 divide-y divide-slate-100">
					{#each d.risk as x (x.s.id)}<li class="flex flex-wrap items-center gap-2 py-2"><span class="min-w-0 flex-1"><a href="/demo/admin/modules/students/siswa/{x.s.id}" class="block truncate text-sm font-medium hover:text-teal-800">{x.s.full_name}</a><span class="block text-xs text-slate-500">{x.s.grade} · {reasons(x)}</span></span><Button size="sm" href="{base}/sesi/baru">Tindak lanjuti</Button></li>{:else}<li class="py-3 text-sm text-slate-500">Tidak ada pemicu risiko.</li>{/each}
				</ul>
			</section>
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Program BK tahun ini</h2>
				<ul class="mt-2 space-y-3">
					{#each d.programs as p (p.id)}
						{@const done = db.count("bk_classical_services", (c) => c.program_id === p.id && c.status === "DONE")}
						{@const total = Math.max(1, db.count("bk_classical_services", (c) => c.program_id === p.id))}
						<li><div class="flex items-center justify-between gap-2 text-sm"><a href="{base}/program/{p.id}" class="min-w-0 truncate hover:text-teal-800">{p.name}</a><StatusBadge value={p.status} /></div><p class="text-xs text-slate-500">{enumLabel(p.component)} · {enumLabel(p.field)}</p><Progress value={p.status === "DONE" ? 100 : Math.round((done / total) * 100)} label="Progres {p.name}" /></li>
					{/each}
				</ul>
			</section>
		</div>
	{/snippet}
</QueryView>
