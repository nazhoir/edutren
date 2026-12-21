<script lang="ts">
import { onDestroy } from "svelte";
import { fileName, fileSize } from "../../core/format";
import Icon from "../Icon.svelte";

interface Props {
	id: string;
	value: unknown;
	onChange: (key: string | null) => void;
	accept?: string;
	disabled?: boolean;
	invalid?: boolean;
	describedBy?: string;
	maxBytes?: number;
	/** Store a data URL (for photo preview). */
	readAsDataUrl?: boolean;
}

const {
	id,
	value,
	onChange,
	accept,
	disabled = false,
	invalid = false,
	describedBy,
	maxBytes = 5 * 1024 * 1024,
	readAsDataUrl = false,
}: Props = $props();
let progress = $state<number | null>(null);
let error = $state<string | null>(null);
let size = $state<number | null>(null);
let input = $state<HTMLInputElement | null>(null);
let activeReader: FileReader | null = null;

onDestroy(() => {
	activeReader?.abort();
});

function pick(event: Event) {
	const file = (event.currentTarget as HTMLInputElement).files?.[0];
	if (!file) return;
	error = null;
	if (file.size > maxBytes) {
		error = `Berkas ${fileSize(file.size)} melebihi batas ${fileSize(maxBytes)}.`;
		return;
	}
	size = file.size;
	activeReader?.abort();
	if (readAsDataUrl) {
		const reader = new FileReader();
		activeReader = reader;
		progress = 50;
		reader.onload = () => {
			if (activeReader === reader) activeReader = null;
			progress = null;
			onChange(String(reader.result ?? ""));
		};
		reader.onerror = () => {
			if (activeReader === reader) activeReader = null;
			progress = null;
			error = "Berkas gagal dibaca.";
		};
		reader.readAsDataURL(file);
		return;
	}
	progress = null;
	size = null;
	error = "Unggah berkas langsung pada bidang ini belum tersambung ke penyimpanan server. Gunakan formulir berkas dokumen resmi.";
	onChange(null);
}
</script>

<div>
	<input bind:this={input} {id} type="file" class="sr-only" {accept} {disabled} onchange={pick} aria-describedby={describedBy} aria-invalid={invalid || error ? "true" : undefined} />
	<div class="flex min-h-11 flex-wrap items-center gap-3 rounded-md border border-dashed px-3 py-2 {invalid || error ? 'border-rose-400 bg-rose-50/40' : 'border-slate-300 bg-white'}">
		<Icon name="upload" size={17} class="text-slate-500" />
		{#if progress !== null}
			<div class="flex-1">
				<p class="text-sm text-slate-700">Mengunggah… {progress}%</p>
				<div class="mt-1 h-1.5 rounded bg-slate-100"><div class="h-full rounded bg-teal-600" style="width: {progress}%"></div></div>
			</div>
		{:else if value}
			<span class="min-w-0 flex-1 truncate text-sm text-slate-800" title={String(value)}>{fileName(value)}{#if size} · {fileSize(size)}{/if}</span>
			{#if !disabled}
				<button type="button" class="rounded px-2 py-1 text-xs font-medium text-teal-800 hover:bg-teal-50" onclick={() => input?.click()}>Ganti</button>
				<button type="button" class="rounded px-2 py-1 text-xs font-medium text-rose-700 hover:bg-rose-50" onclick={() => onChange(null)}>Hapus</button>
			{/if}
		{:else}
			<span class="flex-1 text-sm text-slate-600">Belum ada berkas{accept ? ` (${accept})` : ""}</span>
			<button type="button" class="min-h-9 rounded-md border border-slate-300 bg-white px-3 text-sm font-medium text-slate-800 hover:bg-slate-50" {disabled} onclick={() => input?.click()}>Pilih berkas</button>
		{/if}
	</div>
	{#if error}<p class="mt-1 text-xs text-rose-700" role="alert">{error}</p>{/if}
</div>
