<script lang="ts">
	// Kenaikan kelas & kelulusan: rekomendasi otomatis (rata-rata, kehadiran, mapel < KKTP), keputusan per
	// peserta didik oleh wali kelas/kurikulum, rapat pleno + pengesahan kepala sekolah, lalu diterapkan.
	import { dateId } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { ALL_UNITS } from "../../data/units";
	import { ACTIONS, availableActions, type RowAction } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let batchId = $state("");
	let groupFilter = $state("");
	let target = $state<Row[]>([]);
	let action = $state<RowAction | null>(null);
	let actionTable = $state("edu_promotion_items");
	let creating = $state(false);
	let kind = $state<"KENAIKAN" | "KELULUSAN">("KENAIKAN");

	const batches = $derived(scoped("edu_promotion_batches").sort((a, b) => String(b.created_at).localeCompare(String(a.created_at))));
	const batch = $derived(db.get("edu_promotion_batches", batchId) ?? batches.find((b) => b.status !== "APPLIED") ?? batches[0]);
	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin ACADEMIC_READ.");
		if (demo.activeUnitId === ALL_UNITS) throw new ApiError(422, "UNIT_REQUIRED", "Pilih satu lembaga; kenaikan kelas diputuskan per lembaga.");
		if (!batch) return [];
		return db.where("edu_promotion_items", (i) => i.batch_id === batch.id && (!groupFilter || i.from_group_id === groupFilter)).sort((a, b) => String(db.get("mod_students", a.student_id)?.full_name).localeCompare(String(db.get("mod_students", b.student_id)?.full_name)));
	}, { isEmpty: (rows) => rows.length === 0 });
	const all = $derived(batch ? db.where("edu_promotion_items", (i) => i.batch_id === batch.id) : []);
	const groups = $derived([...new Set(all.map((i) => String(i.from_group_id ?? "")))].filter(Boolean).map((id) => db.get("edu_study_groups", id)).filter((g): g is Row => !!g));
	const editable = $derived(batch?.status === "DRAFT" && demo.can("ACADEMIC_WRITE"));

	function decide(item: Row, key: string) {
		const act = ACTIONS.edu_promotion_items?.find((a) => a.key === key);
		if (!act) return;
		if (act.inputs?.length) {
			actionTable = "edu_promotion_items";
			target = [item];
			action = act;
			return;
		}
		void perform(() => db.update("edu_promotion_items", item.id, { decision: act.to }), { success: `${String(db.get("mod_students", item.student_id)?.full_name)}: ${enumLabel(act.to)}` });
	}

	async function applyRecommendations() {
		const pending = all.filter((i) => i.decision === "PENDING" && i.recommendation !== "TINGGAL" && i.recommendation !== "TIDAK_LULUS");
		await perform(() => {
			for (const i of pending) db.update("edu_promotion_items", i.id, { decision: i.recommendation });
		}, { success: `${pending.length} keputusan mengikuti rekomendasi. Rekomendasi "tidak naik/tidak lulus" tetap diputuskan manual dengan alasan.` });
	}

	function batchAction(a: RowAction) {
		if (!batch) return;
		actionTable = "edu_promotion_batches";
		target = [batch];
		action = a;
	}

	async function createBatch() {
		const period = scoped("edu_academic_periods", (p) => p.is_active === true)[0];
		if (!period) return;
		const students = scoped("mod_students", (s) => s.status === "ACTIVE" && !!s.study_group_id);
		const finalLevel = (s: Row) => /^(XII|IX|Ulya)/.test(String(s.grade));
		const res = await perform(() => {
			const b = db.insert("edu_promotion_batches", { scope_type: "INSTITUTION", scope_id: demo.activeUnitId, name: `${kind === "KENAIKAN" ? "Kenaikan kelas" : "Kelulusan"} ${String(period.name).slice(0, 9)}`, kind, period_from_id: period.id, academic_year_to: "2027/2028", meeting_on: null, minutes_number: null, decided_by: null, status: "DRAFT", note: null });
			for (const s of students.filter((x) => (kind === "KELULUSAN" ? finalLevel(x) : !finalLevel(x)))) {
				const scores = db.where("grd_scores", (x) => x.student_id === s.id && x.status === "FINAL").map((x) => Number(x.score));
				const avg = scores.length ? Math.round((scores.reduce((a, c) => a + c, 0) / scores.length) * 10) / 10 : null;
				const att = db.where("mod_attendance", (a) => a.person_id === s.id);
				const pct = att.length ? Math.round((att.filter((a) => a.status === "PRESENT" || a.status === "LATE").length / att.length) * 1000) / 10 : null;
				const below = scores.filter((x) => x < 75).length;
				const rec = kind === "KELULUSAN" ? "LULUS" : (avg ?? 80) < 70 || below > 4 || (pct ?? 100) < 85 ? "TINGGAL" : "NAIK";
				db.insert("edu_promotion_items", { scope_type: "INSTITUTION", scope_id: demo.activeUnitId, batch_id: b.id, student_id: s.id, from_group_id: s.study_group_id, to_group_name: kind === "KELULUSAN" ? "Alumni" : null, average_score: avg, attendance_pct: pct, below_kktp_count: below, recommendation: rec, decision: "PENDING", reason: null, certificate_number: null });
			}
			batchId = b.id;
		}, { success: "Proses dibuat dengan rekomendasi otomatis untuk setiap peserta didik." });
		if (res.ok) creating = false;
	}
</script>

<PageHeader title={view.label} description="Rekomendasi otomatis dari nilai, kehadiran, dan ketuntasan; keputusan akhir lewat rapat pleno dewan guru dan pengesahan kepala sekolah." icon="trophy" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}{#if demo.can("ACADEMIC_WRITE")}<Button variant="primary" icon="plus" onclick={() => (creating = true)}>Buat proses</Button>{/if}{/snippet}
</PageHeader>

{#if batches.length}
	<div class="mb-3 flex flex-wrap items-center gap-2">
		<label class="sr-only" for="pr-batch">Proses</label>
		<select id="pr-batch" class="min-h-11 min-w-0 flex-1 rounded-md border border-slate-300 bg-white px-3 text-sm sm:flex-none" value={batch?.id ?? ""} onchange={(e) => { batchId = (e.currentTarget as HTMLSelectElement).value; groupFilter = ""; }}>{#each batches as b (b.id)}<option value={b.id}>{b.name} · {enumLabel(b.status)}</option>{/each}</select>
		{#if batch}<StatusBadge value={batch.status} size="md" />{/if}
		{#if batch}{#each availableActions("edu_promotion_batches", batch).filter((a) => demo.can(a.permission)) as a (a.key)}<Button size="sm" variant={a.tone === "danger" ? "danger" : a.key === "apply" || a.key === "approve" ? "primary" : "secondary"} onclick={() => batchAction(a)}>{a.label}</Button>{/each}{/if}
	</div>
{/if}

{#if batch}
	<div class="mb-3 grid gap-3 sm:grid-cols-4">
		<StatCard label={batch.kind === "KELULUSAN" ? "Lulus" : "Naik"} value={String(all.filter((i) => i.decision === "NAIK" || i.decision === "LULUS").length)} tone="success" icon="check-circle" />
		<StatCard label={batch.kind === "KELULUSAN" ? "Tidak lulus" : "Tidak naik"} value={String(all.filter((i) => i.decision === "TINGGAL" || i.decision === "TIDAK_LULUS").length)} tone="danger" icon="x-circle" />
		<StatCard label="Belum diputuskan" value={String(all.filter((i) => i.decision === "PENDING").length)} tone="warning" icon="clock" />
		<StatCard label="Rapat pleno" value={batch.meeting_on ? dateId(batch.meeting_on) : "Belum"} icon="users" hint={batch.minutes_number ? `BA ${String(batch.minutes_number)}` : "Isi saat pengesahan"} />
	</div>
	{#if batch.note}<div class="mb-3"><Banner tone="info">{batch.note}</Banner></div>{/if}
	{#if groups.length}<Tabs tabs={[{ key: "", label: "Semua", count: all.length }, ...groups.map((g) => ({ key: g.id, label: String(g.name), count: all.filter((i) => i.from_group_id === g.id).length }))]} active={groupFilter} onChange={(k) => (groupFilter = k)} />{/if}
	{#if editable}<div class="mb-2 flex flex-wrap items-center gap-2"><Button size="sm" icon="check" onclick={applyRecommendations}>Ikuti rekomendasi untuk yang belum diputuskan</Button><span class="text-xs text-slate-500">Kriteria: mapel di bawah KKTP ≤ 4, kehadiran ≥ 85%, rata-rata ≥ 70 (atur di Kebijakan penilaian).</span></div>{/if}
{/if}

<QueryView {query} skeleton="table" emptyTitle="Belum ada proses" emptyDescription="Buat proses kenaikan kelas atau kelulusan untuk semester aktif.">
	{#snippet children(items)}
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="w-full min-w-[860px] text-sm">
				<thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Peserta didik</th><th class="px-2 py-2">Asal</th><th class="px-2 py-2 text-right">Rata-rata</th><th class="px-2 py-2 text-right">Hadir</th><th class="px-2 py-2 text-right">&lt; KKTP</th><th class="px-2 py-2">Rekomendasi</th><th class="px-2 py-2">Keputusan</th><th class="px-2 py-2">Tujuan</th></tr></thead>
				<tbody>
					{#each items as i (i.id)}
						{@const s = db.get("mod_students", i.student_id)}
						<tr class="border-t border-slate-100 align-top">
							<td class="px-3 py-2"><a class="font-medium hover:text-teal-800" href="/demo/admin/modules/students/siswa/{s?.id}">{s?.full_name ?? "—"}</a><span class="block text-xs text-slate-500">{s?.nis}</span>{#if i.reason}<span class="block text-xs text-rose-800">{i.reason}</span>{/if}</td>
							<td class="px-2 py-2 text-xs">{db.get("edu_study_groups", i.from_group_id)?.name ?? s?.grade ?? "—"}</td>
							<td class="px-2 py-2 text-right tabular-nums">{i.average_score ?? "—"}</td>
							<td class="px-2 py-2 text-right tabular-nums {Number(i.attendance_pct ?? 100) < 85 ? 'font-semibold text-rose-700' : ''}">{i.attendance_pct ?? "—"}%</td>
							<td class="px-2 py-2 text-right tabular-nums {Number(i.below_kktp_count ?? 0) > 4 ? 'font-semibold text-rose-700' : ''}">{i.below_kktp_count ?? 0}</td>
							<td class="px-2 py-2"><StatusBadge value={i.recommendation} /></td>
							<td class="px-2 py-2">
								<StatusBadge value={i.decision} />
								{#if editable}
									<div class="mt-1 flex flex-wrap gap-1">{#each availableActions("edu_promotion_items", i, "decision") as a (a.key)}<Button size="sm" variant={a.tone === "danger" ? "danger" : "subtle"} onclick={() => decide(i, a.key)}>{a.label}</Button>{/each}</div>
								{/if}
							</td>
							<td class="px-2 py-2 text-xs">{i.certificate_number ? `SKL ${String(i.certificate_number)}` : (i.to_group_name ?? "—")}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		{#if batch?.status === "APPLIED" && batch.kind === "KELULUSAN"}<div class="mt-3"><Banner tone="success" title="Kelulusan diterapkan">Lanjutkan lulusan yang melanjutkan di yayasan lewat <a class="underline" href="/demo/admin/modules/students/pindah-lembaga">Pindah lembaga</a> — NIY tetap, nomor induk baru terbit di lembaga tujuan.</Banner></div>{/if}
	{/snippet}
</QueryView>

<ActionDialog table={actionTable} rows={target} {action} onClose={() => (action = null)} />
<Dialog open={creating} title="Buat proses" description="Rekomendasi dihitung dari nilai final, presensi, dan ketuntasan semester aktif." onClose={() => (creating = false)}>
	<div class="space-y-2" role="radiogroup" aria-label="Jenis proses">
		{#each [["KENAIKAN", "Kenaikan kelas", "Semua peserta didik aktif selain tingkat akhir"], ["KELULUSAN", "Kelulusan", "Peserta didik tingkat akhir (XII/IX/Ulya)"]] as [v, l, d] (v)}
			<label class="flex cursor-pointer items-start gap-3 rounded-md border p-3 {kind === v ? 'border-teal-600 bg-teal-50' : 'border-slate-200'}"><input type="radio" name="pr-kind" value={v} checked={kind === v} onchange={() => (kind = v as "KENAIKAN")} class="mt-1 accent-teal-700" /><span><span class="block text-sm font-medium">{l}</span><span class="block text-xs text-slate-500">{d}</span></span></label>
		{/each}
	</div>
	{#snippet footer()}<Button onclick={() => (creating = false)}>Batal</Button><Button variant="primary" onclick={createBatch}>Buat & hitung rekomendasi</Button>{/snippet}
</Dialog>
