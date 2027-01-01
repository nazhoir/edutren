<script lang="ts">
// Per-foundation / per-institution backup scheduler (cron UTC), dataset picker,
// paid backup bucket vs local server ZIP download, and live email/bucket usage summary.
import { onMount } from "svelte";
import { session } from "#lib";
import { dateTimeId, fileSize } from "../../shared/core/format";
import {
	Banner,
	Button,
	confirmDialog,
	Progress,
	stackTable,
} from "../../shared/ui/index";
import { controlClass, controlMonoClass } from "../../shared/ui/form/control";

interface DatasetSpec {
	code: string;
	label: string;
	description: string;
	default_enabled: boolean;
}

interface BackupConfig {
	scope_type: string;
	scope_id: string;
	enabled: boolean;
	cron: string;
	timezone: string;
	datasets: string[];
	retention_count: number;
	last_run_at: string | null;
	next_run_at: string | null;
	last_status: string | null;
	last_error: string | null;
}

interface PaidBackupStatus {
	active: boolean;
	monthly_runs?: number | null;
	runs_used_this_month?: number | null;
	quota_gb: number | null;
	valid_until: string | null;
	upload_url: string | null;
	bucket_name: string | null;
}

interface BackupRow {
	id: string;
	trigger_kind: "manual" | "schedule";
	delivery_mode: "local_zip" | "cloud_bucket";
	file_name: string;
	has_local_file: boolean;
	remote_backup_id: string | null;
	remote_bucket_name: string | null;
	size_bytes: number;
	sha256: string;
	datasets: string[];
	row_count: number;
	status: "SUCCEEDED" | "FAILED";
	error: string | null;
	created_at: string;
}

interface UsageSummary {
	available?: boolean;
	email?: {
		provider?: string;
		used_today?: number;
		limit_today?: number;
		used_month?: number;
		limit_month?: number;
	} | null;
	storage?: {
		backend?: string;
		bucket_name?: string;
		bucket_status?: string;
		used_bytes?: number;
		quota_bytes?: number;
		file_count?: number;
	} | null;
}

interface BackupOverview {
	config: BackupConfig;
	paid_backup: PaidBackupStatus;
	datasets_catalog: DatasetSpec[];
	backups: BackupRow[];
	usage: UsageSummary;
}

const CRON_PRESETS = [
	{ label: "Setiap hari pukul 02:00 WIB (19:00 UTC)", value: "0 19 * * *" },
	{ label: "Setiap hari pukul 23:00 WIB (16:00 UTC)", value: "0 16 * * *" },
	{ label: "Setiap Minggu pukul 02:00 WIB (19:00 UTC)", value: "0 19 * * 0" },
	{ label: "Setiap 6 jam", value: "0 */6 * * *" },
	{ label: "Kustom (cron UTC)", value: "custom" },
];

let loading = $state(true);
let saving = $state(false);
let running = $state(false);
let busyId = $state<string | null>(null);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);

let config = $state<BackupConfig>({
	scope_type: "INSTITUTION",
	scope_id: "",
	enabled: false,
	cron: "0 19 * * *",
	timezone: "Asia/Jakarta",
	datasets: [],
	retention_count: 7,
	last_run_at: null,
	next_run_at: null,
	last_status: null,
	last_error: null,
});
let cronPreset = $state("0 19 * * *");
let paid = $state<PaidBackupStatus>({
	active: false,
	quota_gb: null,
	valid_until: null,
	upload_url: null,
	bucket_name: null,
});
let catalog = $state<DatasetSpec[]>([]);
let backups = $state<BackupRow[]>([]);
let usage = $state<UsageSummary>({ available: false });

function formatDateTimeWib(iso: string | null | undefined): string {
	if (!iso) return "-";
	return `${dateTimeId(iso)} WIB`;
}

function syncPresetFromCron(expr: string) {
	const found = CRON_PRESETS.find((p) => p.value === expr);
	cronPreset = found ? found.value : "custom";
}

function onPresetChange(next: string) {
	cronPreset = next;
	if (next !== "custom") {
		config.cron = next;
	}
}

function toggleDataset(code: string) {
	if (config.datasets.includes(code)) {
		config.datasets = config.datasets.filter((item) => item !== code);
	} else {
		config.datasets = [...config.datasets, code];
	}
}

async function load() {
	loading = true;
	error = null;
	try {
		const res = await session.client.apiList<{ data?: BackupOverview }>("/backups");
		if (res?.data) {
			config = res.data.config;
			syncPresetFromCron(res.data.config.cron);
			paid = res.data.paid_backup;
			catalog = res.data.datasets_catalog ?? [];
			backups = res.data.backups ?? [];
			usage = res.data.usage ?? { available: false };
		}
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat pengaturan cadangan.";
	} finally {
		loading = false;
	}
}

async function saveConfig(e: SubmitEvent) {
	e.preventDefault();
	error = null;
	notice = null;
	if (config.datasets.length === 0) {
		error = "Pilih minimal satu kelompok data untuk dibackup.";
		return;
	}
	saving = true;
	try {
		const res = await session.client.apiWrite<BackupConfig>("/backups/config", {
			method: "PUT",
			body: JSON.stringify({
				enabled: config.enabled,
				cron: config.cron.trim(),
				datasets: config.datasets,
				retention_count: Number(config.retention_count) || 7,
			}),
		});
		if (res.data) {
			config = res.data;
			syncPresetFromCron(res.data.cron);
		}
		notice = "Jadwal dan cakupan data backup disimpan.";
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menyimpan jadwal backup.";
	} finally {
		saving = false;
	}
}

async function runNow() {
	error = null;
	notice = null;
	running = true;
	try {
		const res = await session.client.apiWrite<BackupRow>("/backups/run", {
			method: "POST",
		});
		const row = res.data;
		if (row?.status === "FAILED") {
			error = `Backup gagal diunggah ke bucket cloud (${row.error ?? "kesalahan tidak diketahui"}). ${row.has_local_file ? "Salinan ZIP darurat tetap disimpan di server." : ""}`;
		} else if (row?.delivery_mode === "cloud_bucket") {
			notice = `Backup berhasil diunggah ke bucket khusus backup (${row.remote_bucket_name ?? "cloud"}).`;
		} else {
			notice = `Backup ZIP berhasil dibuat (${fileSize(row?.size_bytes ?? 0)}) dan siap diunduh.`;
		}
		await load();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menjalankan backup sekarang.";
	} finally {
		running = false;
	}
}

async function downloadZip(row: BackupRow) {
	busyId = row.id;
	error = null;
	try {
		const blob = await session.client.downloadBackupZip(row.id);
		const url = URL.createObjectURL(blob);
		const link = document.createElement("a");
		link.href = url;
		link.download = row.file_name || `edutren-backup-${row.id}.zip`;
		document.body.appendChild(link);
		link.click();
		link.remove();
		URL.revokeObjectURL(url);
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal mengunduh file ZIP backup.";
	} finally {
		busyId = null;
	}
}

async function removeBackup(row: BackupRow) {
	if (
		!(await confirmDialog({
			title: "Hapus backup?",
			message: `"${row.file_name}"${row.has_local_file ? " beserta file ZIP di server" : ""} akan dihapus dan tidak bisa dipulihkan.`,
		}))
	) {
		return;
	}
	busyId = row.id;
	error = null;
	notice = null;
	try {
		await session.client.apiWrite(`/backups/${encodeURIComponent(row.id)}`, {
			method: "DELETE",
		});
		notice = "Arsip backup dihapus.";
		await load();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menghapus backup.";
	} finally {
		busyId = null;
	}
}

onMount(() => void load());
</script>

<div class="space-y-6">
	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	{#if loading}
		<p class="py-10 text-center text-sm text-slate-500">Memuat pengaturan cadangan…</p>
	{:else}
		<section class="rounded-xl border border-slate-200 bg-white p-5">
			<div class="flex flex-wrap items-start justify-between gap-3">
				<div>
					<h2 class="text-sm font-semibold text-slate-900">Mode tujuan backup</h2>
					{#if paid.active}
						<p class="mt-1 text-xs text-slate-600">
							Backup Cloud <strong>aktif</strong>
							{#if paid.monthly_runs} ({paid.runs_used_this_month ?? 0}/{paid.monthly_runs} kali bulan ini){/if}
							{#if paid.quota_gb} · maks {paid.quota_gb} GB/arsip{/if}.
							Backup otomatis maupun manual diunggah ke <strong>penyimpanan backup cloud terpisah</strong>
							{#if paid.bucket_name}
								(<span class="font-mono">{paid.bucket_name}</span>)
							{/if}.
						</p>
					{:else}
						<p class="mt-1 text-xs text-slate-600">
							Mode gratis aktif: arsip backup disimpan sebagai <strong>file ZIP biasa di disk server</strong> dan dapat diunduh langsung dari tabel riwayat di bawah. Aktifkan paket backup berbayar di dashboard Edutren untuk unggah otomatis ke bucket backup cloud terpisah.
						</p>
					{/if}
				</div>
				<span
					class="rounded-full px-3 py-1 text-xs font-medium {paid.active
						? 'bg-emerald-50 text-emerald-800'
						: 'bg-slate-100 text-slate-700'}"
				>
					{paid.active ? "Bucket backup berbayar" : "ZIP lokal server"}
				</span>
			</div>

			{#if usage.available}
				<div class="mt-4 grid gap-3 rounded-lg bg-slate-50 p-3 text-xs sm:grid-cols-3">
					{#if usage.storage}
						<div class="space-y-1">
							<p class="font-medium text-slate-800">
								Object Storage: {usage.storage.file_count ?? 0} berkas
							</p>
							{#if usage.storage.bucket_name}
								<p class="break-all font-mono text-[11px] text-slate-500">{usage.storage.bucket_name}</p>
							{/if}
							{#if usage.storage.quota_bytes}
								<Progress
									label={`${fileSize(usage.storage.used_bytes ?? 0)} / ${fileSize(usage.storage.quota_bytes)}`}
									value={usage.storage.used_bytes ?? 0}
									max={usage.storage.quota_bytes}
									showValue
								/>
							{/if}
						</div>
					{/if}
					{#if usage.email}
						{#if (usage.email.limit_today ?? 100) > 0}
							<Progress
								label={`Email hari ini (${usage.email.used_today ?? 0}/${usage.email.limit_today ?? 100})`}
								value={usage.email.used_today ?? 0}
								max={Math.max(1, usage.email.limit_today ?? 100)}
								showValue
							/>
						{:else}
							<div class="flex flex-col justify-center">
								<span class="font-medium text-slate-800">Email hari ini: {usage.email.used_today ?? 0}</span>
								<span class="text-slate-600">Tanpa batas harian</span>
							</div>
						{/if}
						<Progress
							label={`Email bulan ini (${usage.email.used_month ?? 0}/${usage.email.limit_month ?? 500})`}
							value={usage.email.used_month ?? 0}
							max={Math.max(1, usage.email.limit_month ?? 500)}
							showValue
						/>
					{/if}
				</div>
			{/if}
		</section>

		<section class="rounded-xl border border-slate-200 bg-white p-5">
			<div class="mb-4">
				<h2 class="text-sm font-semibold text-slate-900">Jadwal cronjob &amp; data yang dibackup</h2>
				<p class="mt-1 text-xs text-slate-600">
					Atur jam backup menggunakan format cron 5 kolom (UTC). WIB = UTC + 7 jam (contoh: pukul 02:00 WIB ditulis <span class="font-mono">0 19 * * *</span>).
				</p>
			</div>

			<form class="space-y-4" onsubmit={saveConfig}>
				<label class="flex min-h-11 items-center justify-between gap-4 rounded-lg border border-slate-200 px-3 py-2 text-sm">
					<span>
						<span class="block font-medium text-slate-900">Aktifkan backup otomatis</span>
						<span class="block text-xs text-slate-500">
							{#if config.enabled && config.next_run_at}
								Jadwal berikutnya: {formatDateTimeWib(config.next_run_at)}
							{:else}
								Nonaktif (tetap bisa dijalankan manual kapan saja)
							{/if}
						</span>
					</span>
					<input type="checkbox" bind:checked={config.enabled} class="size-4 shrink-0 accent-teal-700" />
				</label>

				<div class="grid gap-3 sm:grid-cols-3">
					<label class="text-xs">
						<span class="mb-1 block font-medium text-slate-700">Preset jadwal (WIB)</span>
						<select
							class={controlClass}
							value={cronPreset}
							onchange={(e) => onPresetChange((e.currentTarget as HTMLSelectElement).value)}
						>
							{#each CRON_PRESETS as preset (preset.value)}
								<option value={preset.value}>{preset.label}</option>
							{/each}
						</select>
					</label>

					<label class="text-xs">
						<span class="mb-1 block font-medium text-slate-700">Ekspresi cron (5 kolom UTC)</span>
						<input
							class={controlMonoClass}
							required
							placeholder="0 19 * * *"
							bind:value={config.cron}
							oninput={() => syncPresetFromCron(config.cron.trim())}
						/>
					</label>

					<label class="text-xs">
						<span class="mb-1 block font-medium text-slate-700">Retensi ZIP lokal (berkas)</span>
						<input
							class={controlClass}
							type="number"
							min="1"
							max="60"
							required
							bind:value={config.retention_count}
						/>
					</label>
				</div>

				<div>
					<p class="mb-2 text-xs font-medium text-slate-700">Data yang akan dibackup</p>
					<div class="grid gap-2 sm:grid-cols-2">
						{#each catalog as item (item.code)}
							<label class="flex items-start gap-2.5 rounded-lg border border-slate-200 p-3 text-xs hover:bg-slate-50">
								<input
									type="checkbox"
									class="mt-0.5 size-4 shrink-0 accent-teal-700"
									checked={config.datasets.includes(item.code)}
									onchange={() => toggleDataset(item.code)}
								/>
								<span>
									<span class="block font-medium text-slate-900">{item.label}</span>
									<span class="mt-0.5 block text-slate-500">{item.description}</span>
								</span>
							</label>
						{/each}
					</div>
				</div>

				{#if config.last_run_at}
					<p class="text-xs text-slate-500">
						Eksekusi terakhir: {formatDateTimeWib(config.last_run_at)} ({config.last_status ?? "-"})
						{#if config.last_error}
							: <span class="text-red-700">{config.last_error}</span>
						{/if}
					</p>
				{/if}

				<div class="flex flex-wrap gap-2">
					<Button type="submit" size="sm" variant="primary" loading={saving}>Simpan jadwal</Button>
					<Button type="button" size="sm" variant="secondary" loading={running} onclick={() => void runNow()}>
						Backup sekarang
					</Button>
				</div>
			</form>
		</section>

		<section class="rounded-xl border border-slate-200 bg-white p-5">
			<h2 class="text-sm font-semibold text-slate-900">Riwayat backup</h2>
			<p class="mt-1 text-xs text-slate-500">Menampilkan hingga 50 backup terbaru untuk ruang kerja aktif.</p>

			{#if backups.length === 0}
				<p class="py-8 text-center text-xs text-slate-500">
					Belum ada arsip backup. Klik "Backup sekarang" atau aktifkan jadwal otomatis.
				</p>
			{:else}
				<div class="mt-4 overflow-x-auto">
					<table {@attach stackTable} class="w-full min-w-[680px] border-collapse text-left text-xs">
						<thead>
							<tr class="border-b border-slate-200 text-slate-500">
								<th class="py-2 pr-3 font-medium">Waktu</th>
								<th class="py-2 pr-3 font-medium">Berkas</th>
								<th class="py-2 pr-3 font-medium">Tujuan</th>
								<th class="py-2 pr-3 text-right font-medium">Ukuran / Baris</th>
								<th class="py-2 pr-3 font-medium">Status</th>
								<th class="py-2 text-right font-medium">Aksi</th>
							</tr>
						</thead>
						<tbody>
							{#each backups as row (row.id)}
								<tr class="border-b border-slate-100 last:border-b-0">
									<td class="py-2.5 pr-3 align-top">
										<div class="font-medium text-slate-900">{formatDateTimeWib(row.created_at)}</div>
										<div class="text-slate-500">{row.trigger_kind === "schedule" ? "Terjadwal" : "Manual"}</div>
									</td>
									<td class="py-2.5 pr-3 align-top">
										<div class="font-mono text-slate-900">{row.file_name}</div>
										<div class="text-slate-500">{row.datasets.length} kelompok data</div>
										{#if row.error}
											<div class="mt-0.5 text-red-700">{row.error}</div>
										{/if}
									</td>
									<td class="py-2.5 pr-3 align-top">
										{#if row.delivery_mode === "cloud_bucket"}
											<span class="font-medium text-emerald-800">Bucket backup</span>
											{#if row.remote_bucket_name}
												<div class="break-all font-mono text-[11px] text-slate-500">{row.remote_bucket_name}</div>
											{/if}
										{:else}
											<span class="font-medium text-slate-800">ZIP lokal server</span>
										{/if}
									</td>
									<td class="py-2.5 pr-3 text-right align-top tabular-nums">
										<div>{fileSize(row.size_bytes)}</div>
										<div class="text-slate-500">{row.row_count} baris</div>
									</td>
									<td class="py-2.5 pr-3 align-top">
										<span
											class="rounded px-2 py-0.5 font-medium {row.status === 'SUCCEEDED'
												? 'bg-emerald-50 text-emerald-800'
												: 'bg-red-50 text-red-800'}"
										>
											{row.status === "SUCCEEDED" ? "Berhasil" : "Gagal"}
										</span>
									</td>
									<td class="py-2.5 text-right align-top">
										<div class="flex justify-end gap-1.5">
											{#if row.has_local_file}
												<Button
													type="button"
													size="sm"
													variant="secondary"
													loading={busyId === row.id}
													onclick={() => void downloadZip(row)}
												>
													Unduh ZIP
												</Button>
											{/if}
											<Button
												type="button"
												size="sm"
												variant="danger"
												loading={busyId === row.id}
												onclick={() => void removeBackup(row)}
											>
												Hapus
											</Button>
										</div>
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			{/if}
		</section>
	{/if}
</div>
