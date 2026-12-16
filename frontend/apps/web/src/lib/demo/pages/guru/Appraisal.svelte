<script lang="ts">
	// Penilaian kinerja saya: riwayat skor, penilaian siklus berjalan (isi refleksi, ajukan).
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	const me = db.persona.teacherEmployeeId;
	let reflection = $state("Menerapkan asesmen diagnostik di awal bab; target semester depan: diferensiasi proses untuk 6 siswa yang belum tuntas.");
	const query = createQuery(() => db.where("mod_appraisals", (a) => a.employee_id === me));
	const INDICATORS = [["Pedagogik", 86], ["Kepribadian", 92], ["Sosial", 88], ["Profesional", 85]] as const;
</script>

<PageHeader title="Penilaian kinerja" description="Penilaian Kinerja Guru (PKG) per tahun ajaran." icon="award" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Penilaian kinerja" }]} />

<QueryView {query} skeleton="cards" emptyTitle="Belum ada penilaian" emptyDescription="Penilaian dibuka SDM pada awal siklus.">
	{#snippet children(rows)}
		<div class="grid gap-4 lg:grid-cols-2">
			{#each rows as a (a.id)}
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<div class="flex items-start justify-between gap-2"><div><p class="font-semibold">{refLabel("mod_appraisal_cycles", a.cycle_id)}</p><p class="text-xs text-slate-500">Skor KPI</p></div><StatusBadge value={a.status} /></div>
					<p class="mt-2 text-3xl font-semibold tabular-nums text-teal-800">{a.kpi_score}</p>
					<div class="mt-3 space-y-2">{#each INDICATORS as [label, score]}<Progress value={score} label="{label} · {score}" />{/each}</div>
					{#if a.supervision_note}<p class="mt-3 rounded bg-slate-50 p-2 text-sm">Catatan supervisi: {a.supervision_note}</p>{/if}
					{#if a.status === "DRAFT"}
						<label class="mt-3 block text-sm"><span class="mb-1 block font-medium">Refleksi diri</span><textarea bind:value={reflection} rows="3" class="w-full rounded-md border border-slate-300 px-3 py-2"></textarea></label>
						<div class="mt-2"><Button variant="primary" onclick={() => perform(() => db.update("mod_appraisals", a.id, { status: "SUBMITTED", supervision_note: reflection }), { success: "Penilaian diajukan ke SDM." })}>Ajukan</Button></div>
					{:else if a.status === "SUBMITTED"}
						<div class="mt-3"><Banner tone="info">Menunggu finalisasi SDM/kepala sekolah.</Banner></div>
					{/if}
				</section>
			{/each}
		</div>
	{/snippet}
</QueryView>
