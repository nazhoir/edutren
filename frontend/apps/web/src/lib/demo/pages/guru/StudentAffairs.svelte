<script lang="ts">
	// Kesiswaan oleh guru/wali kelas: catat poin (pelanggaran/prestasi), rujuk ke BK, lihat kasus yang dibagikan.
	import { page } from "$app/state";
	import { DEMO_TODAY, dateId, isoDate } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { DISCIPLINE } from "../../data/faker";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import EntityPicker from "../../ui/form/EntityPicker.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import { homeroom, studentsOf } from "./ctx";

	let studentId = $state<string | null>(page.url.searchParams.get("siswa"));
	let category = $state<string>(DISCIPLINE[0][0]);
	let note = $state("");
	let refer = $state(false);
	let error = $state("");
	const group = homeroom();
	const query = createQuery(() => {
		const ids = new Set(studentsOf(String(group?.id)).map((s) => s.id));
		return db.where("saf_discipline_points", (p) => ids.has(String(p.student_id))).sort((a, b) => String(b.recorded_on).localeCompare(String(a.recorded_on)));
	});
	const shared = $derived(db.where("bk_case_access", (a) => a.user_id === db.persona.teacherUserId && (!a.expires_at || String(a.expires_at) > new Date().toISOString())));
	const totals = $derived(studentsOf(String(group?.id)).map((s) => ({ s, total: db.where("saf_discipline_points", (p) => p.student_id === s.id).reduce((n, p) => n + Number(p.points), 0) })).sort((a, b) => b.total - a.total).slice(0, 5));

	async function record() {
		error = "";
		if (!studentId) return (error = "Pilih peserta didik.");
		const points = DISCIPLINE.find(([c]) => c === category)?.[1] ?? 0;
		const res = await perform(() => {
			db.insert("saf_discipline_points", { student_id: studentId, points, category, note: note || null, recorded_on: isoDate(DEMO_TODAY) });
			if (refer) db.insert("bk_sessions", { student_id: studentId, counselor_employee_id: null, trigger_source: "DISCIPLINE_ALERT", scheduled_at: null, status: "REQUESTED", notes: null, share_with_guardian: false });
			return points;
		}, { success: (p) => `${p > 0 ? "+" : ""}${p} poin dicatat${refer ? " dan dirujuk ke BK" : ""}; wali menerima notifikasi.` });
		if (res.ok) {
			note = "";
			refer = false;
		}
	}
</script>

<PageHeader title="Kesiswaan & BK" description="Wali kelas {group?.name}: catat poin dan rujuk siswa ke guru BK." icon="flag" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Kesiswaan & BK" }]} />

<div class="grid gap-4 lg:grid-cols-[22rem_1fr]">
	<section class="space-y-3 rounded-lg border border-slate-200 bg-white p-4">
		<h2 class="text-sm font-semibold">Catat poin</h2>
		<div><label class="mb-1 block text-sm font-medium" for="sa-student">Peserta didik</label><EntityPicker id="sa-student" table="mod_students" value={studentId} onChange={(v) => (studentId = v)} filter={(r) => r.study_group_id === group?.id && r.status === "ACTIVE"} invalid={!!error} /></div>
		<label class="block text-sm"><span class="mb-1 block font-medium">Kategori</span><select bind:value={category} class="min-h-11 w-full rounded-md border border-slate-300 px-3">{#each DISCIPLINE as [c, p]}<option value={c}>{c} ({p > 0 ? "+" : ""}{p})</option>{/each}</select></label>
		<label class="block text-sm"><span class="mb-1 block font-medium">Catatan</span><textarea bind:value={note} rows="2" class="w-full rounded-md border border-slate-300 px-3 py-2"></textarea></label>
		<label class="flex items-center gap-2 text-sm"><input type="checkbox" bind:checked={refer} class="size-4 accent-teal-700" />Rujuk ke guru BK</label>
		{#if error}<p class="text-sm text-rose-700" role="alert">{error}</p>{/if}
		<Button variant="primary" full icon="check" onclick={record}>Simpan</Button>
		<Banner tone="info">Akumulasi 50 poin memicu SP1 otomatis dan panggilan orang tua (diproses kesiswaan).</Banner>
	</section>
	<div class="space-y-4">
		<section class="rounded-lg border border-slate-200 bg-white p-4"><h2 class="text-sm font-semibold">Poin tertinggi di kelas</h2><ul class="mt-2 divide-y divide-slate-100 text-sm">{#each totals as t (t.s.id)}<li class="flex justify-between py-2"><span>{t.s.full_name}</span><span class="font-semibold tabular-nums {t.total >= 50 ? 'text-rose-700' : t.total >= 25 ? 'text-amber-800' : ''}">{t.total}</span></li>{/each}</ul></section>
		<QueryView {query} skeleton="list" compact emptyTitle="Belum ada catatan" emptyDescription="Catatan poin kelas akan muncul di sini.">
			{#snippet children(rows)}
				<section class="rounded-lg border border-slate-200 bg-white p-4"><h2 class="text-sm font-semibold">Catatan terbaru</h2><ul class="mt-2 divide-y divide-slate-100 text-sm">{#each rows.slice(0, 12) as p (p.id)}<li class="flex flex-wrap justify-between gap-2 py-2"><span><span class="font-medium">{refLabel("mod_students", p.student_id)}</span> · {p.category}</span><span class="text-xs text-slate-500">{dateId(p.recorded_on)} · <span class="font-semibold {Number(p.points) < 0 ? 'text-emerald-700' : 'text-rose-700'}">{Number(p.points) > 0 ? "+" : ""}{p.points}</span></span></li>{/each}</ul></section>
			{/snippet}
		</QueryView>
		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<h2 class="text-sm font-semibold">Kasus BK yang dibagikan kepada Anda</h2>
			<ul class="mt-2 divide-y divide-slate-100 text-sm">{#each shared as a (a.id)}{@const c = db.get("bk_cases", a.case_id)}<li class="py-2"><div class="flex justify-between gap-2"><span class="font-medium">{refLabel("mod_students", c?.student_id)}</span><StatusBadge value={c?.status} /></div><p class="text-xs text-slate-600">{c?.summary}</p><p class="text-[11px] text-slate-500">Akses sampai {dateId(a.expires_at)} · diberikan konselor</p></li>{:else}<li class="py-2 text-slate-500">Tidak ada kasus yang dibagikan.</li>{/each}</ul>
		</section>
	</div>
</div>
