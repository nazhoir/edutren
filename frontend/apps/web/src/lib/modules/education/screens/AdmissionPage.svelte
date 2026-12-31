<script lang="ts">
// Where applicants find the form, and which waves they can choose there today.
import { session } from "#lib";
import { dateId } from "../../../shared/core/format";
import { Banner, Button, StatusBadge } from "../../../shared/ui/index";

let { rows }: { rows: unknown[] } = $props();

interface Wave {
	id: string;
	name: string;
	academic_year: string | null;
	opens_on: string;
	closes_on: string;
	status: string;
	open_now: boolean;
	quota: number;
	applicants: number;
	accepted: number;
}

let page = $state<{ path: string | null; waves: Wave[] } | null>(null);
let error = $state<string | null>(null);
let copied = $state(false);

const url = $derived(page?.path ? `${window.location.origin}${page.path}` : "");
const open = $derived(page?.waves.filter((wave) => wave.open_now) ?? []);
/** Marked open, but today is outside its dates. */
const waiting = $derived(
	page?.waves.filter((wave) => wave.status === "OPEN" && !wave.open_now) ?? [],
);

// Adding, opening, or closing a wave reads the list again; what applicants see changes with it.
$effect(() => {
	void rows;
	void load();
});

async function load() {
	error = null;
	try {
		page = (
			await session.client.apiList<{ data: NonNullable<typeof page> }>(
				"/students/ppdb-waves/public-page",
			)
		).data;
	} catch (e) {
		error = e instanceof Error ? e.message : "Alamat pendaftaran gagal dimuat.";
	}
}

async function copy() {
	try {
		await navigator.clipboard.writeText(url);
		copied = true;
	} catch {
		error = "Alamat tidak bisa disalin otomatis. Salin dari teksnya.";
	}
}
</script>

{#if error}<Banner tone="warning">{error}</Banner>{/if}
{#if page?.path}
	<section class="rounded-lg border border-slate-200 bg-white p-4" aria-labelledby="admission-page-title">
		<div class="flex flex-wrap items-center justify-between gap-3">
			<div class="min-w-0">
				<h2 id="admission-page-title" class="text-sm font-semibold text-slate-900">Halaman pendaftaran untuk calon peserta didik</h2>
				<a href={page.path} target="_blank" rel="noopener" class="mt-0.5 block text-sm break-all text-teal-800 underline">{url}</a>
			</div>
			<div class="flex flex-wrap gap-2">
				<Button icon="copy" onclick={() => void copy()}>{copied ? "Tersalin" : "Salin alamat"}</Button>
				<Button icon="external-link" href={page.path}>Lihat halaman</Button>
			</div>
		</div>
		{#if open.length}
			<ul class="mt-3 divide-y divide-slate-100 border-t border-slate-200 text-sm">
				{#each open as wave (wave.id)}
					<li class="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 py-2">
						<span class="font-medium text-slate-900">{wave.name}{wave.academic_year ? `, ${wave.academic_year}` : ""}</span>
						<span class="flex flex-wrap items-center gap-3 text-slate-700 tabular-nums">
							{wave.applicants} pendaftar, {wave.accepted} dari {wave.quota} kursi terisi
							<StatusBadge value={wave.status} />
						</span>
					</li>
				{/each}
			</ul>
		{:else}
			<p class="mt-3 border-t border-slate-200 pt-3 text-sm text-amber-900">
				{waiting.length
					? `Pendaftar belum bisa memilih ${waiting[0].name}: tanggalnya ${dateId(waiting[0].opens_on)} sampai ${dateId(waiting[0].closes_on)}.`
					: page.waves.length
						? "Belum ada gelombang yang dibuka. Tekan Buka atau tutup pendaftaran pada salah satu gelombang."
						: "Belum ada gelombang. Tambah gelombang, lalu buka pendaftarannya."}
			</p>
		{/if}
	</section>
{/if}
