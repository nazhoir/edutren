<script lang="ts">
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { PostrenApiError } from "@postren/api-client";
	import PageHeader from "../../lib/demo/ui/PageHeader.svelte";
	import StatusBadge from "../../lib/demo/ui/StatusBadge.svelte";
	import { session } from "#lib";

	interface RunRow {
		id: string;
		period: string;
		cutoff_date: string | null;
		status: string;
	}
	interface JournalRow {
		id: string;
		journal_number: string;
		status: string;
	}
	interface JobRow {
		id: string;
		direction: string;
		status: string;
		transport_status: string;
		transport_attempts: number;
		last_error: string | null;
	}

	let runs = $state<RunRow[]>([]);
	let jobs = $state<JobRow[]>([]);
	let period = $state("");
	let cutoffDate = $state("");
	let journalId = $state("");
	let notice = $state<string | null>(null);
	let errorMessage = $state<string | null>(null);
	let busy = $state(false);

	function describe(err: unknown): string {
		return err instanceof PostrenApiError ? err.message : "Permintaan gagal.";
	}

	async function load() {
		try {
			[runs, jobs] = await Promise.all([
				session.client.request<RunRow[]>("/payroll/runs"),
				session.client.request<JobRow[]>("/pddikti/jobs"),
			]);
		} catch (err) {
			errorMessage = describe(err);
		}
	}

	async function createRun(event: SubmitEvent) {
		event.preventDefault();
		busy = true;
		errorMessage = null;
		notice = null;
		try {
			const run = await session.client.request<RunRow>("/payroll/runs", {
				method: "POST",
				body: JSON.stringify({
					period,
					cutoff_date: cutoffDate || null,
				}),
			});
			notice = `Run ${run.period} dibuat dengan cutoff ${run.cutoff_date ?? "tanpa cutoff"}.`;
			period = "";
			cutoffDate = "";
			await load();
		} catch (err) {
			errorMessage = describe(err);
		} finally {
			busy = false;
		}
	}

	async function reverseJournal(event: SubmitEvent) {
		event.preventDefault();
		busy = true;
		errorMessage = null;
		notice = null;
		try {
			const row = await session.client.request<JournalRow>(
				`/accounting/journals/${journalId.trim()}/reverse`,
				{ method: "POST" },
			);
			notice = `Jurnal ${row.journal_number} dibalik dengan status ${row.status}.`;
			journalId = "";
		} catch (err) {
			errorMessage = describe(err);
		} finally {
			busy = false;
		}
	}

	async function dispatch(job: JobRow) {
		busy = true;
		errorMessage = null;
		notice = null;
		try {
			const row = await session.client.request<JobRow>(
				`/pddikti/jobs/${job.id}/dispatch`,
				{ method: "POST" },
			);
			notice =
				row.transport_status === "SENT"
					? `Job terkirim dalam ${row.transport_attempts} percobaan.`
					: `Job gagal: ${row.last_error ?? "tanpa pesan"}`;
			await load();
		} catch (err) {
			errorMessage = describe(err);
		} finally {
			busy = false;
		}
	}

	onMount(async () => {
		if (!session.hasSession()) {
			await goto("/login");
			return;
		}
		await load();
	});
</script>

<svelte:head>
	<title>Operasional | Postren</title>
</svelte:head>

<div class="space-y-6">
	<PageHeader
		title="Operasional batch"
		description="Penggajian dengan cutoff klaim, pembalikan jurnal akuntansi, dan pengiriman job feeder PDDIKTI."
		icon="layers"
		crumbs={[{ label: "Admin", href: "/" }, { label: "Operasional" }]}
	/>

	{#if notice}
		<p class="rounded-md border border-emerald-200 bg-emerald-50 p-3 text-sm text-emerald-800">{notice}</p>
	{/if}
	{#if errorMessage}
		<p class="rounded-md border border-red-200 bg-red-50 p-3 text-sm text-red-800">{errorMessage}</p>
	{/if}

	<section class="rounded-xl border border-slate-200 bg-white p-6">
		<h2 class="text-lg font-semibold text-slate-900">Penggajian</h2>
		<form class="mt-4 flex flex-wrap items-end gap-3" onsubmit={createRun}>
			<label class="text-sm font-medium text-slate-700">
				Periode
				<input
					class="mt-1 block rounded-md border border-slate-300 px-3 py-2"
					placeholder="2026-12"
					bind:value={period}
					required
				/>
			</label>
			<label class="text-sm font-medium text-slate-700">
				Cutoff Klaim
				<input
					class="mt-1 block rounded-md border border-slate-300 px-3 py-2"
					type="date"
					bind:value={cutoffDate}
				/>
			</label>
			<button
				class="min-h-11 rounded-md bg-teal-700 px-5 text-sm font-semibold text-white hover:bg-teal-800 disabled:opacity-60"
				type="submit"
				disabled={busy}
			>
				Buat Run
			</button>
		</form>
		<ul class="mt-4 divide-y divide-slate-100 text-sm">
			{#each runs as run (run.id)}
				<li class="flex flex-wrap justify-between gap-2 py-2">
					<span class="font-medium text-slate-800">{run.period}</span>
					<span class="text-slate-600">cutoff {run.cutoff_date ?? "-"}</span>
					<StatusBadge value={run.status} />
				</li>
			{:else}
				<li class="py-2 text-slate-500">Belum ada run penggajian.</li>
			{/each}
		</ul>
	</section>

	<section class="rounded-xl border border-slate-200 bg-white p-6">
		<h2 class="text-lg font-semibold text-slate-900">Balik Jurnal</h2>
		<form class="mt-4 flex flex-wrap items-end gap-3" onsubmit={reverseJournal}>
			<label class="text-sm font-medium text-slate-700">
				ID Jurnal
				<input
					class="mt-1 block w-96 max-w-full rounded-md border border-slate-300 px-3 py-2"
					placeholder="UUID jurnal POSTED"
					bind:value={journalId}
					required
				/>
			</label>
			<button
				class="min-h-11 rounded-md bg-teal-700 px-5 text-sm font-semibold text-white hover:bg-teal-800 disabled:opacity-60"
				type="submit"
				disabled={busy}
			>
				Balik
			</button>
		</form>
	</section>

	<section class="rounded-xl border border-slate-200 bg-white p-6">
		<h2 class="text-lg font-semibold text-slate-900">Antrean Feeder</h2>
		<ul class="mt-4 divide-y divide-slate-100 text-sm">
			{#each jobs as job (job.id)}
				<li class="flex flex-wrap items-center justify-between gap-3 py-2">
					<span class="text-slate-700">
						{job.direction} · pre-flight {job.status} · kirim {job.transport_status}
						{#if job.transport_attempts > 0}· {job.transport_attempts}x{/if}
					</span>
					<button
						class="min-h-11 rounded-md border border-slate-300 px-4 text-sm font-semibold text-slate-800 hover:bg-slate-50 disabled:opacity-60"
						type="button"
						disabled={busy || job.direction !== "PUSH"}
						onclick={() => dispatch(job)}
					>
						Kirim
					</button>
				</li>
			{:else}
				<li class="py-2 text-slate-500">Belum ada job sinkronisasi.</li>
			{/each}
		</ul>
	</section>
</div>
