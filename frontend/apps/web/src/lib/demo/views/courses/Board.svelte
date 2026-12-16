<script lang="ts">
	// Papan angkatan kursus: dibuka (pendaftaran), berjalan, selesai, batal — kuota, progres sesi,
	// kehadiran, pembayaran, dan kelulusan kompetensi per angkatan.
	import { dateId } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { availableActions, type RowAction } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	const COLUMNS: [string, string][] = [
		["OPEN", "Pendaftaran dibuka"],
		["RUNNING", "Berjalan"],
		["FINISHED", "Selesai"],
		["CANCELLED", "Dibatalkan"],
	];
	let target = $state<Row[]>([]);
	let action = $state<RowAction | null>(null);

	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin ACADEMIC_READ.");
		return scoped("crs_batches").sort((a, b) => String(a.starts_on).localeCompare(String(b.starts_on)));
	}, { isEmpty: (rows) => rows.length === 0 });

	function stats(b: Row) {
		const enrolled = db.where("crs_enrollments", (e) => e.batch_id === b.id && e.status !== "WITHDRAWN");
		const sessions = db.where("crs_sessions", (s) => s.batch_id === b.id);
		const done = sessions.filter((s) => s.status === "DONE");
		const att = db.where("crs_session_attendance", (a) => done.some((s) => s.id === a.session_id));
		const present = att.length ? Math.round((att.filter((a) => a.status === "HADIR").length / att.length) * 100) : null;
		const paid = enrolled.filter((e) => e.payment_status === "PAID").length;
		const completed = enrolled.filter((e) => e.status === "COMPLETED").length;
		return { enrolled: enrolled.length, sessions: sessions.length, done: done.length, present, paid, completed };
	}
</script>

<PageHeader title={view.label} description="Seluruh angkatan per status. Mulai angkatan setelah minimal 3 peserta membayar; selesaikan untuk menghitung nilai akhir & menerbitkan sertifikat." icon="grid" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}{#if demo.can("ACADEMIC_WRITE")}<Button variant="primary" icon="plus" href="/demo/admin/modules/{module.code}/angkatan/baru">Buka angkatan</Button>{/if}{/snippet}
</PageHeader>

<QueryView {query} skeleton="cards" emptyTitle="Belum ada angkatan" emptyDescription="Buka angkatan baru dari program kursus.">
	{#snippet children(batches)}
		<div class="grid gap-3 md:grid-cols-2 xl:grid-cols-4">
			{#each COLUMNS as [status, label] (status)}
				{@const list = batches.filter((b) => b.status === status)}
				<section class="min-w-0 rounded-lg bg-slate-100/70 p-2" aria-label={label}>
					<h2 class="flex items-center justify-between px-1 pb-2 text-xs font-semibold tracking-wide text-slate-600 uppercase">{label}<span class="rounded-full bg-white px-2 text-slate-700">{list.length}</span></h2>
					<ul class="space-y-2">
						{#each list as b (b.id)}
							{@const st = stats(b)}
							{@const program = db.get("crs_programs", b.program_id)}
							<li class="rounded-md border border-slate-200 bg-white p-3 shadow-sm">
								<a href="/demo/admin/modules/{module.code}/angkatan/{b.id}" class="block text-sm font-semibold break-words hover:text-teal-800">{program?.name}</a>
								<p class="text-xs text-slate-500">{b.name} · {db.get("mod_employees", b.instructor_employee_id)?.full_name ?? "—"}</p>
								<p class="text-xs text-slate-500">{dateId(b.starts_on)} – {dateId(b.ends_on)} · {b.schedule_note}</p>
								<div class="mt-2 space-y-1 text-xs">
									<p>{st.enrolled}/{b.quota} peserta · {st.paid} lunas</p>
									{#if status !== "OPEN"}<Progress value={st.done} max={Math.max(1, st.sessions)} label="Sesi {st.done}/{st.sessions}" showValue /><p class="text-slate-500">Sesi {st.done}/{st.sessions}{st.present !== null ? ` · hadir ${st.present}%` : ""}{status === "FINISHED" ? ` · lulus ${st.completed}` : ""}</p>{/if}
								</div>
								{#each availableActions("crs_batches", b).filter((a) => demo.can(a.permission)).slice(0, 1) as a (a.key)}<div class="mt-2"><Button size="sm" variant={a.tone === "danger" ? "danger" : "subtle"} onclick={() => { target = [b]; action = a; }}>{a.label}</Button></div>{/each}
							</li>
						{:else}<li class="px-1 py-2 text-xs text-slate-500">Kosong</li>{/each}
					</ul>
				</section>
			{/each}
		</div>
	{/snippet}
</QueryView>
<ActionDialog table="crs_batches" rows={target} {action} onClose={() => (action = null)} />
