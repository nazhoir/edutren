<script lang="ts">
import { onDestroy } from "svelte";
import { fileName, fileSize } from "../../core/format";
import Icon from "../Icon.svelte";

interface Props {
	id: string;
	value: unknown;
	onChange: (key: string | null) => void;
	/** Store the file and return the reference to keep. */
	upload: (file: File) => Promise<string>;
	accept?: string;
	disabled?: boolean;
	invalid?: boolean;
	describedBy?: string;
	maxBytes?: number;
}

const {
	id,
	value,
	onChange,
	upload,
	accept,
	disabled = false,
	invalid = false,
	describedBy,
	maxBytes = 5 * 1024 * 1024,
}: Props = $props();
let busy = $state(false);
let error = $state<string | null>(null);
/** The file picked in this form; a stored value only holds a reference. */
let picked = $state<{ ref: string; name: string; size: number } | null>(null);
let input = $state<HTMLInputElement | null>(null);
let seq = 0;
const shownName = $derived(
	picked && picked.ref === value
		? `${picked.name} · ${fileSize(picked.size)}`
		: String(value ?? "").startsWith("file:")
			? "Berkas tersimpan"
			: fileName(value),
);
const KIND: [RegExp, string][] = [
	[/^image\//, "gambar"],
	[/^audio\//, "audio"],
	[/pdf$/, "PDF"],
	[/epub/, "EPUB"],
];
/** `accept` in words, e.g. "gambar atau PDF". */
const kinds = $derived(
	[
		...new Set(
			(accept ?? "")
				.split(",")
				.map((type) => type.trim())
				.filter(Boolean)
				.map((type) => KIND.find(([pattern]) => pattern.test(type))?.[1] ?? type),
		),
	].join(" atau "),
);

onDestroy(() => {
	seq++;
});

async function pick(event: Event) {
	const target = event.currentTarget as HTMLInputElement;
	const file = target.files?.[0];
	// Picking the same file again after an error must fire another change event.
	target.value = "";
	if (!file) return;
	error = null;
	if (file.size > maxBytes) {
		error = `Berkas ${fileSize(file.size)} melebihi batas ${fileSize(maxBytes)}.`;
		return;
	}
	const mine = ++seq;
	busy = true;
	try {
		const ref = await upload(file);
		if (mine !== seq) return;
		picked = { ref, name: file.name, size: file.size };
		onChange(ref);
	} catch (e) {
		if (mine === seq)
			error = e instanceof Error ? e.message : "Berkas gagal diunggah.";
	} finally {
		if (mine === seq) busy = false;
	}
}
</script>

<div>
	<input bind:this={input} {id} type="file" class="sr-only" {accept} {disabled} onchange={pick} aria-describedby={describedBy} aria-invalid={invalid || error ? "true" : undefined} />
	<div class="flex min-h-11 flex-wrap items-center gap-3 rounded-md border border-dashed px-3 py-2 {invalid || error ? 'border-rose-400 bg-rose-50/40' : 'border-slate-300 bg-white'}">
		<Icon name="upload" size={17} class="text-slate-500" />
		{#if busy}
			<p class="flex-1 text-sm text-slate-700" role="status">Mengunggah berkas…</p>
		{:else if value}
			<span class="min-w-0 flex-1 truncate text-sm text-slate-800" title={shownName}>{shownName}</span>
			{#if !disabled}
				<button type="button" class="min-h-9 cursor-pointer rounded px-2 text-sm font-medium text-teal-800 hover:bg-teal-50" onclick={() => input?.click()}>Ganti</button>
				<button type="button" class="min-h-9 cursor-pointer rounded px-2 text-sm font-medium text-rose-700 hover:bg-rose-50" onclick={() => onChange(null)}>Hapus</button>
			{/if}
		{:else}
			<span class="flex-1 text-sm text-slate-600">Belum ada berkas{kinds ? ` (${kinds})` : ""}</span>
			<button type="button" class="min-h-9 cursor-pointer rounded-md border border-slate-300 bg-white px-3 text-sm font-medium text-slate-800 hover:bg-slate-50" {disabled} onclick={() => input?.click()}>Pilih berkas</button>
		{/if}
	</div>
	{#if error}<p class="mt-1 text-xs text-rose-700" role="alert">{error}</p>{/if}
</div>
