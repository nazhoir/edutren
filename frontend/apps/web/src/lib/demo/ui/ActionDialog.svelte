<script lang="ts">
	import type { BulkResult, FieldDef, Row } from "../core/types";
	import { bulkAction, runAction } from "../data/api";
	import { titleOf } from "../data/titles";
	import type { RowAction } from "../data/workflows";
	import { perform } from "../state/query.svelte";
	import Banner from "./Banner.svelte";
	import Button from "./Button.svelte";
	import Dialog from "./Dialog.svelte";
	import FieldInput from "./form/FieldInput.svelte";

	interface Props {
		table: string;
		rows: Row[];
		action: RowAction | null;
		onClose: () => void;
		onDone?: (rows: Row[]) => void;
	}

	const { table, rows, action, onClose, onDone }: Props = $props();
	let values = $state<Record<string, unknown>>({});
	let errors = $state<Record<string, string>>({});
	let busy = $state(false);
	let result = $state<BulkResult | null>(null);
	const bulk = $derived(rows.length > 1);
	const fields = $derived<FieldDef[]>(
		(action?.inputs ?? []).map((i) => ({ name: i.name, label: i.label, kind: i.kind, required: !!i.required, options: i.options, ref: i.ref, placeholder: i.placeholder, hint: i.hint, min: i.min, max: i.max, span: i.kind === "textarea" ? 2 : 1 })),
	);

	$effect(() => {
		if (!action) return;
		const first = rows[0];
		const init: Record<string, unknown> = {};
		for (const input of action.inputs ?? []) if (input.initial && first) init[input.name] = input.initial(first);
		values = init;
		errors = {};
		result = null;
	});

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (!action) return;
		const missing: Record<string, string> = {};
		for (const f of fields) if (f.required && (values[f.name] === undefined || values[f.name] === null || values[f.name] === "")) missing[f.name] = `${f.label} wajib diisi.`;
		errors = missing;
		if (Object.keys(missing).length) return;
		busy = true;
		if (bulk) {
			const res = await perform(() => bulkAction(table, rows.map((r) => r.id), action, values), { success: (r) => `${r.ok.length} data berhasil, ${r.failed.length} gagal.`, successTone: "info" });
			busy = false;
			if (res.ok) {
				result = res.value;
				onDone?.(rows);
			}
			return;
		}
		const row = rows[0] as Row;
		const res = await perform(() => runAction(table, row.id, action, values), { success: (r) => r.message });
		busy = false;
		if (res.ok) {
			onDone?.([res.value.row]);
			onClose();
		} else if (res.error.fieldErrors) errors = res.error.fieldErrors;
	}
</script>

<Dialog open={!!action} title={action ? (bulk ? `${action.label} — ${rows.length} data` : action.label) : ""} description={!bulk && rows[0] ? titleOf(table, rows[0]) : undefined} onClose={onClose} size={result ? "lg" : "md"}>
	{#if result}
		<div class="space-y-3">
			<Banner tone={result.failed.length ? "warning" : "success"} title="{result.ok.length} berhasil · {result.failed.length} gagal">
				Hasil diproses per baris; baris yang gagal tidak mengubah data lain.
			</Banner>
			{#if result.failed.length}
				<div class="overflow-x-auto rounded-md border border-slate-200">
					<table class="w-full text-sm">
						<thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Data</th><th class="px-3 py-2">Alasan gagal</th></tr></thead>
						<tbody>
							{#each result.failed as f}<tr class="border-t border-slate-100"><td class="px-3 py-2">{f.label}</td><td class="px-3 py-2 text-rose-700">{f.reason}</td></tr>{/each}
						</tbody>
					</table>
				</div>
			{/if}
		</div>
	{:else}
		<form id="action-form" class="space-y-4" onsubmit={submit} novalidate>
			{#if action?.confirm}<Banner tone={action.tone === "danger" ? "danger" : "warning"}>{action.confirm}</Banner>{/if}
			{#if bulk}<p class="text-sm text-slate-700">Aksi akan dijalankan untuk <strong>{rows.length}</strong> data terpilih (maks. 500). Data yang statusnya tidak sesuai akan dilewati dan dilaporkan.</p>{/if}
			{#if fields.length}
				<div class="grid gap-4 sm:grid-cols-2">
					{#each fields as field (field.name)}
						<FieldInput {field} value={values[field.name]} error={errors[field.name]} onChange={(v) => (values = { ...values, [field.name]: v })} idPrefix="act" context={values} />
					{/each}
				</div>
			{:else if !action?.confirm && !bulk}
				<p class="text-sm text-slate-700">Lanjutkan aksi <strong>{action?.label}</strong>?</p>
			{/if}
		</form>
	{/if}
	{#snippet footer()}
		{#if result}
			<Button variant="primary" onclick={onClose}>Selesai</Button>
		{:else}
			<Button onclick={onClose} disabled={busy}>Batal</Button>
			<Button variant={action?.tone === "danger" ? "danger" : "primary"} loading={busy} onclick={() => (document.getElementById("action-form") as HTMLFormElement | null)?.requestSubmit()}>{action?.label}</Button>
		{/if}
	{/snippet}
</Dialog>
