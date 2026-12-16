<script lang="ts">
	// Perwalian dosen PA: KRS mahasiswa bimbingan (setujui/tolak dengan alasan), cek batas SKS berdasarkan
	// IPS semester lalu, dan ringkasan IPK/status setiap mahasiswa.
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { actionsFor, type RowAction } from "../../data/workflows";
	import { createQuery } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import Transcript from "../../widgets/Transcript.svelte";

	let tab = $state("SUBMITTED");
	let target = $state<Row[]>([]);
	let action = $state<RowAction | null>(null);
	let viewing = $state<Row | null>(null);

	const advisees = $derived(db.where("mod_students", (s) => s.advisor_employee_id === db.persona.teacherEmployeeId && (s.status === "ACTIVE" || s.status === "ON_LEAVE")));
	const query = createQuery(() => db.where("pt_krs_entries", (k) => advisees.some((s) => s.id === k.student_id) && (!tab || k.status === tab)), { isEmpty: (rows) => rows.length === 0 });

	function lastIps(studentId: unknown): number | null {
		const sems = db.where("pt_student_semesters", (s) => s.student_id === studentId && s.ips !== null).sort((a, b) => Number(b.semester_no) - Number(a.semester_no));
		return sems[0] ? Number(sems[0].ips) : null;
	}

	function maxSks(ips: number | null): number {
		if (ips === null || ips >= 3) return 24;
		if (ips >= 2.5) return 21;
		if (ips >= 2) return 18;
		return 15;
	}

	function act(krs: Row, key: string) {
		target = [krs];
		action = actionsFor("pt_krs_entries").find((a) => a.key === key) ?? null;
	}
</script>

<PageHeader title="Perwalian KRS" description="Setujui KRS mahasiswa bimbingan setelah memeriksa beban SKS dan prasyarat. Mahasiswa tidak dapat kuliah sebelum KRS disetujui." icon="clipboard-check" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Perwalian" }]} />

<Tabs tabs={[{ key: "SUBMITTED", label: "Menunggu persetujuan", count: db.count("pt_krs_entries", (k) => k.status === "SUBMITTED" && advisees.some((s) => s.id === k.student_id)) }, { key: "APPROVED", label: "Disetujui" }, { key: "REJECTED", label: "Ditolak" }, { key: "DRAFT", label: "Belum diajukan" }, { key: "", label: "Semua" }]} active={tab} onChange={(k) => (tab = k)} />

<QueryView {query} skeleton="list" emptyTitle="Tidak ada KRS" emptyDescription="Tidak ada KRS mahasiswa bimbingan pada status ini.">
	{#snippet children(rows)}
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each rows as k (k.id)}
				{@const s = db.get("mod_students", k.student_id)}
				{@const ips = lastIps(k.student_id)}
				{@const limit = maxSks(ips)}
				{@const items = db.where("pt_krs_items", (i) => i.krs_id === k.id)}
				<li class="px-3 py-3 sm:px-4">
					<div class="flex flex-wrap items-center gap-2">
						<span class="min-w-0 flex-1"><span class="block truncate text-sm font-semibold">{s?.full_name}</span><span class="block text-xs text-slate-500">{s?.nis} · semester {k.semester} · IPS lalu {ips ?? "—"} · batas {limit} SKS</span></span>
						<span class="text-sm tabular-nums {Number(k.total_sks) > limit ? 'font-semibold text-rose-700' : ''}">{k.total_sks} SKS</span>
						<StatusBadge value={k.status} />
					</div>
					<p class="mt-1 text-xs text-slate-600">{items.map((i) => db.get("pt_courses", db.get("pt_class_offerings", i.offering_id)?.course_id)?.name).join(" · ")}</p>
					{#if Number(k.total_sks) > limit}<p class="mt-1 text-xs text-rose-700">Melebihi batas SKS berdasarkan IPS — tolak atau minta kurangi mata kuliah.</p>{/if}
					<div class="mt-2 flex flex-wrap gap-2">
						{#if k.status === "SUBMITTED"}<Button size="sm" variant="primary" onclick={() => act(k, "approve")}>Setujui</Button><Button size="sm" variant="danger" onclick={() => act(k, "reject")}>Tolak</Button>{/if}
						<Button size="sm" variant="ghost" onclick={() => (viewing = s ?? null)}>KHS & transkrip</Button>
					</div>
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>
<ActionDialog table="pt_krs_entries" rows={target} {action} onClose={() => (action = null)} />
<Dialog open={!!viewing} size="xl" title="KHS & transkrip {viewing?.full_name ?? ''}" onClose={() => (viewing = null)}>{#if viewing}{#key viewing.id}<Transcript studentId={viewing.id} />{/key}{/if}</Dialog>
