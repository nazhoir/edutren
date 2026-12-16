<script lang="ts">
	// Absensi ibadah santri 7 hari terakhir (sholat berjamaah 5 waktu); dipakai ulang portal wali.
	import { addDays, DEMO_TODAY, dateId, isoDate } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import { db } from "../../data/db.svelte";
	import { createQuery } from "../../state/query.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";

	interface Props {
		studentId?: string;
		home?: string;
	}

	const { studentId = db.persona.studentId, home = "/demo/student" }: Props = $props();
	const PRAYERS = ["SUBUH", "DZUHUR", "ASHAR", "MAGHRIB", "ISYA"];
	const CLS: Record<string, string> = { BERJAMAAH: "bg-emerald-500", MASBUQ: "bg-sky-500", TIDAK_HADIR: "bg-rose-500", UDZUR: "bg-slate-400", IZIN: "bg-amber-400" };
	const days = Array.from({ length: 7 }, (_, i) => isoDate(addDays(DEMO_TODAY, -i)));
	const query = createQuery(() => db.where("pst_prayer_attendance", (a) => a.student_id === studentId && days.includes(String(a.attendance_date))), { isEmpty: (rows) => rows.length === 0 });
</script>

<PageHeader title="Ibadah" description="Sholat berjamaah 5 waktu yang dicatat musyrif selama 7 hari terakhir." icon="clipboard-check" crumbs={[{ label: "Beranda", href: home }, { label: "Ibadah" }]} />

<QueryView {query} skeleton="table" emptyTitle="Belum ada catatan" emptyDescription="Absensi ibadah dicatat untuk santri mukim.">
	{#snippet children(rows)}
		{@const counted = rows.filter((r) => r.status !== "UDZUR")}
		<div class="mb-3 grid gap-3 sm:grid-cols-3">
			<StatCard label="Berjamaah" value="{counted.length ? Math.round((counted.filter((r) => r.status === 'BERJAMAAH').length / counted.length) * 100) : 0}%" icon="check-circle" tone="success" />
			<StatCard label="Masbuq" value={String(rows.filter((r) => r.status === "MASBUQ").length)} icon="clock" tone="info" />
			<StatCard label="Tidak hadir" value={String(rows.filter((r) => r.status === "TIDAK_HADIR").length)} icon="x-circle" tone="danger" />
		</div>
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="w-full min-w-[420px] text-sm">
				<thead class="bg-slate-50 text-xs text-slate-600"><tr><th class="px-3 py-2 text-left">Tanggal</th>{#each PRAYERS as p (p)}<th class="px-2 py-2 text-center">{enumLabel(p)}</th>{/each}</tr></thead>
				<tbody>
					{#each days as d (d)}
						<tr class="border-t border-slate-100"><td class="px-3 py-2">{dateId(d)}</td>{#each PRAYERS as p (p)}{@const r = rows.find((x) => x.attendance_date === d && x.prayer === p)}<td class="px-2 py-2 text-center">{#if r}<span class="mx-auto block size-3 rounded-full {CLS[String(r.status)]}" title={enumLabel(r.status)}></span><span class="sr-only">{enumLabel(r.status)}</span>{:else}<span class="text-slate-300">·</span>{/if}</td>{/each}</tr>
					{/each}
				</tbody>
			</table>
		</div>
		<p class="mt-2 flex flex-wrap gap-3 text-xs text-slate-600">{#each Object.entries(CLS) as [k, c] (k)}<span class="flex items-center gap-1"><span class="size-2.5 rounded-full {c}"></span>{enumLabel(k)}</span>{/each}</p>
	{/snippet}
</QueryView>
