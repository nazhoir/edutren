<script lang="ts">
// The student's own study plans: open one for a semester, pick the classes, and submit it.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import type { Row } from "../../../../shared/core/index";
import {
	Banner,
	Button,
	confirmDialog,
	EmptyState,
	PageHeader,
	StatusBadge,
} from "../../../../shared/ui/index";
import { type KrsOpening, OWN_KRS, planState } from "../../studyPlan";
import KrsClasses from "./KrsClasses.svelte";

const { home }: { home: string } = $props();

type Page = { data?: Row[]; meta?: { next_cursor?: string | null } };

let plans = $state<Row[]>([]);
let cursor = $state<string | null>(null);
let opening = $state<KrsOpening | null>(null);
let loading = $state(true);
let error = $state<string | null>(null);
let failed = $state<string | null>(null);
let notice = $state<string | null>(null);
/** Id of the plan or semester a request runs for. */
let busy = $state<string | null>(null);
let picking = $state<Row | null>(null);

const messageOf = (e: unknown, fallback: string) =>
	e instanceof Error ? e.message : fallback;

const readPlans = (after: string | null) =>
	session.client.apiList<Page>(
		"/portal/academic/krs",
		`limit=50${after ? `&cursor=${after}` : ""}`,
	);

async function load() {
	loading = plans.length === 0;
	error = null;
	try {
		const [list, open] = await Promise.all([
			readPlans(null),
			session.client.apiList<{ data: KrsOpening }>(`${OWN_KRS}/periods`),
		]);
		plans = list.data ?? [];
		cursor = list.meta?.next_cursor ?? null;
		opening = open.data;
	} catch (e) {
		error = messageOf(e, "KRS gagal dimuat.");
	} finally {
		loading = false;
	}
}

async function run(id: string, fallback: string, work: () => Promise<void>) {
	if (busy) return;
	busy = id;
	failed = null;
	notice = null;
	try {
		await work();
	} catch (e) {
		failed = messageOf(e, fallback);
	} finally {
		busy = null;
	}
}

const more = () =>
	run("more", "KRS gagal dimuat.", async () => {
		const page = await readPlans(cursor);
		plans = [...plans, ...(page.data ?? [])];
		cursor = page.meta?.next_cursor ?? null;
	});

const open = (period: KrsOpening["periods"][number]) =>
	run(period.id, "KRS gagal dibuat.", async () => {
		const { data } = await session.client.apiWrite<Row>(OWN_KRS, {
			method: "POST",
			body: JSON.stringify({ period_id: period.id }),
		});
		await load();
		picking = data;
	});

async function move(row: Row) {
	const step = planState(row).next;
	if (!step) return;
	const submits = step.status === "SUBMITTED";
	if (
		!(await confirmDialog(
			submits
				? {
						title: "Ajukan KRS ke dosen PA?",
						message: `${row.period_name ?? "Semester ini"}, ${row.total_sks} SKS. Kelasnya terkunci sampai dosen PA memutuskan atau Anda menariknya kembali.`,
						confirmLabel: "Ajukan KRS",
						tone: "primary",
					}
				: {
						title: "Tarik kembali KRS ini?",
						message:
							"KRS kembali menjadi draf. Ajukan lagi setelah pilihan kelasnya selesai diubah.",
						confirmLabel: "Tarik kembali",
						tone: "primary",
					},
		))
	)
		return;
	await run(String(row.id), "Status KRS gagal diubah.", async () => {
		await session.client.apiWrite(`${OWN_KRS}/${row.id}/status`, {
			method: "POST",
			body: JSON.stringify({ status: step.status }),
		});
		notice = submits
			? "KRS diajukan ke dosen PA."
			: "KRS ditarik kembali menjadi draf.";
		await load();
	});
}

onMount(() => void load());
</script>

<svelte:head>
	<title>KRS saya · Edutren</title>
</svelte:head>

<div class="space-y-5">
	<PageHeader title="KRS saya" description="Pilih kelas tiap semester, lalu ajukan ke dosen PA." crumbs={[{ label: "Beranda", href: home }, { label: "KRS saya" }]} />

	{#if failed}<Banner tone="danger">{failed}</Banner>{/if}
	{#if notice}<Banner tone="success">{notice}</Banner>{/if}

	{#if error}
		<ErrorState message={error} onRetry={load} />
	{:else if loading}
		<LoadingState label="Memuat KRS…" />
	{:else}
		{#if opening?.blocked}<Banner tone="info">{opening.blocked}</Banner>{/if}
		{#if opening?.periods.length}
			<section aria-labelledby="krs-open">
				<h2 id="krs-open" class="mb-2 text-sm font-semibold text-slate-900">Semester yang belum diisi</h2>
				<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white">
					{#each opening.periods as period (period.id)}
						<li class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
							<div class="min-w-0">
								<p class="font-medium break-words text-slate-900">{period.name}</p>
								<p class="text-sm text-slate-600">Semester {period.semester}</p>
							</div>
							<Button variant="primary" icon="plus" loading={busy === period.id} disabled={busy !== null} label="Isi KRS {period.name}" onclick={() => void open(period)}>Isi KRS</Button>
						</li>
					{/each}
				</ul>
			</section>
		{/if}
		{#if plans.length > 0}
			<section aria-labelledby="krs-plans">
				<h2 id="krs-plans" class="mb-2 text-sm font-semibold text-slate-900">KRS yang sudah dibuat</h2>
				<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white">
					{#each plans as row (row.id)}
						{@const state = planState(row)}
						{@const name = String(row.period_name ?? `Semester ${row.semester}`)}
						<li class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
							<div class="min-w-0 flex-1 basis-64">
								<p class="flex flex-wrap items-center gap-2 font-medium text-slate-900">
									<span class="break-words">{name}</span>
									<StatusBadge value={row.status} />
								</p>
								<p class="text-sm text-slate-600 tabular-nums">{[`Semester ${row.semester}`, `${row.total_sks} SKS`, row.study_program_name].filter(Boolean).join(" · ")}</p>
								<p class="text-sm text-slate-700">{state.note}</p>
							</div>
							<div class="flex flex-wrap gap-2">
								<Button variant={state.open && !state.next ? "primary" : "secondary"} disabled={busy !== null} label="{state.open ? 'Pilih' : 'Lihat'} kelas {name}" onclick={() => (picking = row)}>{state.open ? "Pilih kelas" : "Lihat kelas"}</Button>
								{#if state.next}
									<Button variant={state.next.status === "SUBMITTED" ? "primary" : "secondary"} loading={busy === row.id} disabled={busy !== null} label="{state.next.label} {name}" onclick={() => void move(row)}>{state.next.label}</Button>
								{/if}
							</div>
						</li>
					{/each}
				</ul>
				{#if cursor}
					<div class="mt-3 flex justify-center"><Button loading={busy === "more"} onclick={() => void more()}>Muat lagi</Button></div>
				{/if}
			</section>
		{:else if !opening?.blocked && !opening?.periods.length}
			<EmptyState icon="clipboard" title="Belum ada KRS" description="Semester tampil di sini setelah kampus membuka kelas untuk program studi Anda." />
		{/if}
	{/if}
</div>

{#if picking}
	<KrsClasses
		row={picking}
		own
		onClose={() => (picking = null)}
		onDone={(message) => {
			picking = null;
			notice = message;
			void load();
		}}
	/>
{/if}
