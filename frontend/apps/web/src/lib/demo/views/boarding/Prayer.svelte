<script lang="ts">
	// Absensi ibadah: sholat berjamaah 5 waktu per asrama; musyrif mengisi per waktu sholat, santri putri
	// dapat bertanda uzur. Rekap 7 hari per santri untuk pembinaan.
	import { addDays, dateId, DEMO_TODAY, isoDate } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	const PRAYERS = ["SUBUH", "DZUHUR", "ASHAR", "MAGHRIB", "ISYA"];
	const STATUSES = ["BERJAMAAH", "MASBUQ", "TIDAK_HADIR", "UDZUR", "IZIN"];
	const CLS: Record<string, string> = { BERJAMAAH: "bg-emerald-600 text-white", MASBUQ: "bg-sky-600 text-white", TIDAK_HADIR: "bg-rose-600 text-white", UDZUR: "bg-slate-500 text-white", IZIN: "bg-amber-500 text-white" };
	let date = $state(isoDate(DEMO_TODAY));
	let prayer = $state("SUBUH");
	let dormId = $state("");
	const dorms = $derived(scoped("edu_dormitories"));
	const dorm = $derived(dorms.find((d) => d.id === dormId) ?? dorms[0]);

	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin ACADEMIC_READ.");
		const placements = db.where("edu_dorm_placements", (p) => p.dormitory_id === dorm?.id && p.status === "ACTIVE");
		return placements.map((p) => db.get("mod_students", p.student_id)).filter((s): s is Row => !!s).sort((a, b) => String(a.full_name).localeCompare(String(b.full_name)));
	}, { isEmpty: (rows) => rows.length === 0 });

	function record(s: Row): Row | undefined {
		return db.first("pst_prayer_attendance", (a) => a.student_id === s.id && a.attendance_date === date && a.prayer === prayer);
	}

	function set(s: Row, status: string) {
		const existing = record(s);
		if (existing) db.update("pst_prayer_attendance", existing.id, { status });
		else db.insert("pst_prayer_attendance", { scope_type: "INSTITUTION", scope_id: s.scope_id, attendance_date: date, student_id: s.id, prayer, status });
	}

	async function allPresent(students: Row[]) {
		await perform(() => {
			for (const s of students) if (!record(s)) set(s, "BERJAMAAH");
		}, { success: `Santri yang belum diisi ditandai berjamaah (${enumLabel(prayer)}).` });
	}

	function weekly(s: Row): number | null {
		const from = isoDate(addDays(new Date(`${date}T00:00:00Z`), -6));
		const rows = db.where("pst_prayer_attendance", (a) => a.student_id === s.id && String(a.attendance_date) >= from && String(a.attendance_date) <= date && a.status !== "UDZUR");
		return rows.length ? Math.round((rows.filter((a) => a.status === "BERJAMAAH").length / rows.length) * 100) : null;
	}
</script>

<PageHeader title={view.label} description="Sholat berjamaah 5 waktu per asrama. Rekap pekanan dipakai musyrif untuk pembinaan dan dilaporkan ke wali." icon="clipboard-check" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]} />

<div class="mb-3 flex flex-wrap gap-2">
	<label class="sr-only" for="pr-dorm">Asrama</label>
	<select id="pr-dorm" value={dorm?.id ?? ""} onchange={(e) => (dormId = (e.currentTarget as HTMLSelectElement).value)} class="min-h-11 min-w-0 flex-1 rounded-md border border-slate-300 bg-white px-3 text-sm sm:flex-none">{#each dorms as d (d.id)}<option value={d.id}>{d.name}</option>{/each}</select>
	<label class="sr-only" for="pr-date">Tanggal</label>
	<input id="pr-date" type="date" bind:value={date} max={isoDate(DEMO_TODAY)} class="min-h-11 rounded-md border border-slate-300 px-3 text-sm" />
</div>
<Tabs tabs={PRAYERS.map((p) => ({ key: p, label: enumLabel(p) }))} active={prayer} onChange={(k) => (prayer = k)} />

<QueryView {query} skeleton="list" emptyTitle="Asrama kosong" emptyDescription="Belum ada santri ditempatkan di asrama ini.">
	{#snippet children(students)}
		{@const filled = students.filter((s) => record(s))}
		<div class="mb-3 grid gap-3 sm:grid-cols-4">
			<StatCard label="Berjamaah" value={String(filled.filter((s) => record(s)?.status === "BERJAMAAH").length)} tone="success" icon="check-circle" />
			<StatCard label="Masbuq" value={String(filled.filter((s) => record(s)?.status === "MASBUQ").length)} tone="info" icon="clock" />
			<StatCard label="Tidak hadir" value={String(filled.filter((s) => record(s)?.status === "TIDAK_HADIR").length)} tone="danger" icon="x-circle" />
			<StatCard label="Belum diisi" value={String(students.length - filled.length)} tone="warning" icon="alert" />
		</div>
		{#if demo.can("ACADEMIC_WRITE") && students.length > filled.length}<div class="mb-2"><Button size="sm" icon="check" onclick={() => allPresent(students)}>Tandai sisanya berjamaah</Button></div>{/if}
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each students as s (s.id)}
				{@const r = record(s)}
				{@const wk = weekly(s)}
				<li class="flex flex-wrap items-center gap-2 px-3 py-2.5 sm:px-4">
					<span class="min-w-0 flex-1"><span class="block truncate text-sm font-medium">{s.full_name}</span><span class="block text-xs text-slate-500">{wk === null ? "Belum ada rekap" : `Berjamaah ${wk}% (7 hari s.d. ${dateId(date)})`}</span></span>
					<div class="flex flex-wrap gap-1" role="radiogroup" aria-label="Status {s.full_name}">
						{#each STATUSES as st (st)}<button type="button" role="radio" aria-checked={r?.status === st} disabled={!demo.can("ACADEMIC_WRITE")} class="min-h-9 rounded-full px-2.5 text-xs font-medium ring-1 ring-inset {r?.status === st ? `${CLS[st]} ring-transparent` : 'bg-white text-slate-700 ring-slate-300 hover:bg-slate-50'}" onclick={() => set(s, st)}>{enumLabel(st)}</button>{/each}
					</div>
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>
