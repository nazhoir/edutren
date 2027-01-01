<script lang="ts">
// Current vs latest version, schema migration status, and cron-configurable update check.
import { onMount } from "svelte";
import { session } from "#lib";
import { dateTimeShortId } from "../../shared/core/format";
import { Banner, Button, StatusBadge } from "../../shared/ui/index";
import { controlClass } from "../../shared/ui/form/control";
import UpdateRunPanel from "./UpdateRunPanel.svelte";

interface VersionState {
	current_version: string;
	latest_version: string | null;
	update_outdated: boolean;
	update_required: boolean;
	release_title: string | null;
	release_notes: string | null;
	checked_at: string | null;
	last_error: string | null;
	cron: string;
	next_run_at: string | null;
	last_run_at: string | null;
	schema_migrations_count: number;
	schema_latest_version: string | null;
	module_migrations_count: number;
}

let info = $state<VersionState | null>(null);
/** Stored as cron in UTC; the labels are in WIB. */
const SCHEDULES = [
	{ cron: "0 * * * *", label: "Setiap jam" },
	{ cron: "0 2 * * *", label: "Setiap hari pukul 09.00 WIB" },
	{ cron: "0 2 * * 1", label: "Setiap Senin pukul 09.00 WIB" },
];
let cronInput = $state("0 2 * * *");
let loading = $state(true);
let checking = $state(false);
let saving = $state(false);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);

async function load() {
	loading = true;
	error = null;
	try {
		const res = await session.client.apiList<{ data?: VersionState }>("/system/version");
		info = res?.data ?? null;
		if (info?.cron) cronInput = info.cron;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat informasi versi.";
	} finally {
		loading = false;
	}
}

async function checkNow() {
	checking = true;
	error = null;
	notice = null;
	try {
		const res = await session.client.apiWrite<VersionState>("/system/version/check", {
			method: "POST",
		});
		if (!res?.data) {
			error = "Respons pengecekan versi kosong.";
			return;
		}
		info = res.data;
		notice = info.update_outdated && info.latest_version
			? `Versi baru ${info.latest_version} tersedia.`
			: "Pengecekan selesai. Aplikasi sudah mutakhir atau belum ada rilis lebih baru.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal mengecek versi terbaru.";
	} finally {
		checking = false;
	}
}

async function saveCron(e: SubmitEvent) {
	e.preventDefault();
	saving = true;
	error = null;
	notice = null;
	try {
		const res = await session.client.apiWrite<VersionState>("/system/version/schedule", {
			method: "PUT",
			body: JSON.stringify({ cron: cronInput.trim() }),
		});
		if (!res?.data) {
			error = "Respons jadwal versi kosong.";
			return;
		}
		info = res.data;
		cronInput = info.cron;
		notice = "Jadwal pemeriksaan versi disimpan.";
	} catch (err) {
		error = err instanceof Error ? err.message : "Jadwal gagal disimpan.";
	} finally {
		saving = false;
	}
}

onMount(() => void load());
</script>

<section class="space-y-4 rounded-xl border border-slate-200 bg-white p-5" aria-labelledby="version-card-title">
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div>
			<h2 id="version-card-title" class="text-sm font-semibold text-slate-900">Versi aplikasi &amp; sinkronisasi skema</h2>
			<p class="mt-1 text-xs text-slate-600">
				Lihat versi terbaru, pasang dari sini, dan atur kapan pemeriksaan otomatis berjalan.
			</p>
		</div>
		<div class="flex flex-wrap items-center gap-2">
			{#if info}
				<StatusBadge
					value={info.update_required ? "OVERDUE" : info.update_outdated ? "PENDING" : "ACTIVE"}
					label={info.update_required ? "Wajib diperbarui" : info.update_outdated ? "Pembaruan tersedia" : "Mutakhir"}
				/>
			{/if}
			<Button size="sm" variant="secondary" icon="refresh" loading={checking} onclick={() => void checkNow()}>
				Cek versi sekarang
			</Button>
		</div>
	</div>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	{#if loading}
		<p class="text-xs text-slate-500">Memuat informasi versi…</p>
	{:else if info}
		<dl class="grid grid-cols-2 gap-3 lg:grid-cols-4">
			<div class="rounded-lg border border-slate-200 bg-slate-50 p-3">
				<dt class="text-xs text-slate-500">Versi terpasang</dt>
				<dd class="mt-1 font-mono text-lg font-semibold text-slate-900">{info.current_version}</dd>
			</div>
			<div class="rounded-lg border border-teal-200 bg-teal-50/60 p-3">
				<dt class="text-xs text-teal-800">Versi terbaru</dt>
				<dd class="mt-1 font-mono text-lg font-semibold text-teal-950">{info.latest_version ?? "Belum dicek"}</dd>
			</div>
			<div class="rounded-lg border border-slate-200 bg-white p-3">
				<dt class="text-xs text-slate-500">Migrasi skema inti</dt>
				<dd class="mt-1 text-sm font-semibold text-slate-900 tabular-nums">{info.schema_migrations_count} terpasang</dd>
				{#if info.schema_latest_version}
					<dd class="font-mono text-[11px] text-slate-500">{info.schema_latest_version}</dd>
				{/if}
			</div>
			<div class="rounded-lg border border-slate-200 bg-white p-3">
				<dt class="text-xs text-slate-500">Migrasi modul</dt>
				<dd class="mt-1 text-sm font-semibold text-slate-900 tabular-nums">{info.module_migrations_count} terpasang</dd>
			</div>
		</dl>

		{#if info.last_error}
			<Banner tone="warning">{info.last_error}</Banner>
		{/if}
		{#if info.update_outdated && info.release_notes}
			<div class="rounded-lg border border-amber-200 bg-amber-50 p-3 text-xs text-amber-950">
				<p class="font-semibold">{info.release_title ?? `Rilis ${info.latest_version}`}</p>
				<p class="mt-1 whitespace-pre-line">{info.release_notes}</p>
			</div>
		{/if}

		<UpdateRunPanel current={info.current_version} latest={info.update_outdated ? info.latest_version : null} />

		<form class="flex flex-wrap items-end gap-2 border-t border-slate-100 pt-3" onsubmit={saveCron}>
			<label class="min-w-52 flex-1 text-xs sm:max-w-sm">
				<span class="mb-1 block font-medium text-slate-700">Periksa versi baru</span>
				<select class={controlClass} bind:value={cronInput}>
					{#each SCHEDULES as option (option.cron)}
						<option value={option.cron}>{option.label}</option>
					{/each}
					{#if !SCHEDULES.some((option) => option.cron === info?.cron)}
						<option value={info.cron}>Jadwal khusus ({info.cron})</option>
					{/if}
				</select>
			</label>
			<Button type="submit" variant="primary" loading={saving} disabled={cronInput === info.cron}>Simpan jadwal</Button>
		</form>

		<p class="text-[11px] text-slate-500">
			Cek terakhir: {info.checked_at ? dateTimeShortId(info.checked_at) : "belum pernah"} ·
			Jadwal berikutnya: {info.next_run_at ? dateTimeShortId(info.next_run_at) : "menunggu giliran"}
		</p>
	{/if}
</section>
