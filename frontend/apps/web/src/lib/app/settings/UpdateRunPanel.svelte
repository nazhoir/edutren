<script lang="ts">
// The update button, its progress, and its history on the Server page (superadmin).
import { onDestroy, onMount } from "svelte";
import { session } from "#lib";
import { dateTimeShortId } from "../../shared/core/format";
import { Banner, Button, Dialog, Icon, StatusBadge } from "../../shared/ui/index";
import {
	type UpdateInfo,
	runningUpdate,
	updateNotes,
	updateSteps,
	versionText,
} from "./versionUpdate";

interface Props {
	current: string;
	/** The newer release, or `null` when this server is up to date. */
	latest: string | null;
}
const { current, latest }: Props = $props();

let info = $state<UpdateInfo | null>(null);
let error = $state<string | null>(null);
let copied = $state<string | null>(null);
let asking = $state(false);
let backedUp = $state(false);
let starting = $state(false);
let startError = $state<string | null>(null);
/** The server does not answer, which is normal while it restarts. */
let offline = $state(false);
let finished = $state(false);
let timer: ReturnType<typeof setTimeout> | undefined;
let closed = false;

const running = $derived(runningUpdate(info));
const last = $derived(info?.runs[0] ?? null);
// The server only goes away in the last step, so the last answer is out of date by then.
const steps = $derived(updateSteps(offline ? "INSTALL" : (info?.step ?? null)));
const panel = $derived(info?.method === "WEBHOOK");

function show(next: UpdateInfo | null) {
	const before = running;
	info = next;
	const now = next?.runs[0];
	if (before && now?.id === before.id && now.status === "SUCCEEDED") {
		// The open page still runs the old version.
		finished = true;
		timer = setTimeout(() => location.reload(), 4000);
	} else if (runningUpdate(next)) {
		watch();
	}
}

function watch() {
	clearTimeout(timer);
	if (!closed) timer = setTimeout(() => void load(), 3000);
}

async function load() {
	try {
		const res = await session.client.apiList<{ data?: UpdateInfo }>("/system/update");
		if (closed) return;
		offline = false;
		error = null;
		show(res?.data ?? null);
	} catch (e) {
		if (closed) return;
		if (running) {
			offline = true;
			watch();
		} else {
			error = e instanceof Error ? e.message : "Gagal memuat status pembaruan.";
		}
	}
}

async function start() {
	if (!latest) return;
	starting = true;
	startError = null;
	try {
		const res = await session.client.apiWrite<UpdateInfo>("/system/update", {
			method: "POST",
			body: JSON.stringify({ version: latest, backup_confirmed: backedUp }),
		});
		asking = false;
		show(res.data);
	} catch (e) {
		startError = e instanceof Error ? e.message : "Pembaruan gagal dimulai.";
	} finally {
		starting = false;
	}
}

async function copy(text: string) {
	try {
		await navigator.clipboard.writeText(text);
		copied = "Perintah disalin.";
	} catch {
		copied = "Tidak bisa menyalin otomatis. Pilih teksnya, lalu salin.";
	}
}

onMount(() => void load());
onDestroy(() => {
	closed = true;
	clearTimeout(timer);
});
</script>

{#if error}
	<Banner tone="danger">
		{error}
		{#snippet actions()}<Button size="sm" icon="refresh" onclick={() => void load()}>Coba lagi</Button>{/snippet}
	</Banner>
{/if}

{#if finished && last}
	<Banner tone="success" title="Edutren sudah versi {versionText(last.target_version)}">
		Halaman dimuat ulang otomatis.
		{#snippet actions()}<Button size="sm" icon="refresh" onclick={() => location.reload()}>Muat ulang sekarang</Button>{/snippet}
	</Banner>
{:else if running}
	<div class="rounded-lg border border-teal-200 bg-teal-50/60 p-4" role="status">
		<p class="text-sm font-semibold text-slate-900">
			Memperbarui dari {versionText(running.from_version)} ke {versionText(running.target_version)}
		</p>
		<p class="mt-1 text-xs text-slate-600">
			{#if offline}
				Server sedang dimulai ulang. Halaman ini tersambung kembali sendiri.
			{:else if running.method === "WEBHOOK"}
				Panel server sedang memasang versi baru. Rinciannya ada di log deploy panel.
			{:else}
				Halaman ini boleh ditutup; pembaruan tetap berjalan di server.
			{/if}
		</p>
		{#if running.method !== "WEBHOOK"}
			<ol class="mt-3 space-y-2">
				{#each steps as step (step.code)}
					<li class="flex items-center gap-2 text-sm {step.state === 'waiting' ? 'text-slate-500' : 'text-slate-900'}">
						<span class="grid size-5 shrink-0 place-items-center">
							{#if step.state === "done"}
								<Icon name="check-circle" size={18} class="text-emerald-700" />
							{:else if step.state === "current"}
								<span class="size-3 animate-pulse rounded-full bg-teal-700"></span>
							{:else}
								<span class="size-3 rounded-full border border-slate-300"></span>
							{/if}
						</span>
						<span class={step.state === "current" ? "font-semibold" : ""}>{step.label}</span>
					</li>
				{/each}
			</ol>
		{/if}
	</div>
{:else if info}
	{#if last?.status === "FAILED"}
		<Banner tone="danger" title="Pembaruan ke {versionText(last.target_version)} gagal">
			{last.message ?? "Penyebabnya tidak diketahui."}
		</Banner>
	{/if}
	{#if latest && info.blocked_reason}
		<Banner tone="info" title="Versi {versionText(latest)} belum bisa dipasang dari halaman ini">
			<p>{info.blocked_reason}</p>
			{#if info.command}
				<code class="mt-2 block break-all rounded bg-white/70 p-2 text-xs">{info.command}</code>
			{/if}
			{#if copied}<p class="mt-1 text-xs">{copied}</p>{/if}
			{#snippet actions()}
				{#if info?.command}<Button size="sm" icon="copy" onclick={() => void copy(info?.command ?? "")}>Salin perintah</Button>{/if}
			{/snippet}
		</Banner>
	{:else if latest}
		<div class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-teal-200 bg-teal-50/60 p-3">
			<p class="min-w-0 flex-1 basis-60 text-sm text-slate-700">
				Versi {versionText(latest)} siap dipasang dari halaman ini, tanpa membuka server.
			</p>
			<Button
				variant="primary"
				icon="download"
				onclick={() => {
					backedUp = false;
					startError = null;
					asking = true;
				}}
			>
				Perbarui ke {versionText(latest)}
			</Button>
		</div>
	{/if}
{/if}

{#if info?.log && !finished}
	<details class="rounded-lg border border-slate-200 p-3 text-xs">
		<summary class="cursor-pointer font-medium text-slate-700">Rincian untuk tim teknis</summary>
		<pre class="mt-2 max-h-72 overflow-auto whitespace-pre-wrap break-words text-slate-600">{info.log}</pre>
	</details>
{/if}

{#if info && info.runs.some((run) => run.status !== "RUNNING")}
	<div>
		<h3 class="text-xs font-semibold text-slate-700">Riwayat pembaruan</h3>
		<ul class="mt-2 divide-y divide-slate-100 rounded-lg border border-slate-200">
			{#each info.runs.filter((run) => run.status !== "RUNNING") as run (run.id)}
				<li class="flex flex-wrap items-center justify-between gap-2 px-3 py-2 text-xs text-slate-600">
					<span class="min-w-0">
						<span class="font-medium text-slate-900">{versionText(run.from_version)} ke {versionText(run.target_version)}</span>
						· {dateTimeShortId(run.requested_at)}{run.requested_by_name ? ` · ${run.requested_by_name}` : ""}
					</span>
					<StatusBadge value={run.status} />
				</li>
			{/each}
		</ul>
	</div>
{/if}

<Dialog
	open={asking}
	title="Perbarui Edutren ke {versionText(latest)}?"
	description="Versi yang terpasang sekarang: {versionText(current)}."
	onClose={() => (asking = false)}
>
	<ul class="list-disc space-y-2 pl-5 text-sm text-slate-700">
		{#each updateNotes(info?.method ?? "SYSTEMD") as note (note)}<li>{note}</li>{/each}
	</ul>
	{#if panel}
		<label class="mt-4 flex items-start gap-2 text-sm text-slate-900">
			<input type="checkbox" class="mt-0.5 size-4 accent-teal-700" bind:checked={backedUp} />
			Database sudah saya cadangkan.
		</label>
	{/if}
	{#if startError}<div class="mt-4"><Banner tone="danger">{startError}</Banner></div>{/if}
	{#snippet footer()}
		<Button onclick={() => (asking = false)}>Batal</Button>
		<Button
			variant="primary"
			icon="download"
			loading={starting}
			reason={panel && !backedUp ? "Cadangkan database dulu, lalu centang konfirmasinya." : null}
			onclick={() => void start()}
		>
			Perbarui sekarang
		</Button>
	{/snippet}
</Dialog>
