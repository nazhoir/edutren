<script lang="ts">
	import { rupiah } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import MoneyInput from "../../ui/form/MoneyInput.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	const lines = $derived(db.where("mod_journal_lines", (l) => l.journal_id === row.id));
	const debit = $derived(lines.reduce((s, l) => s + Number(l.debit_minor), 0));
	const credit = $derived(lines.reduce((s, l) => s + Number(l.credit_minor), 0));
	const editable = $derived(row.status === "DRAFT" && demo.can("FINANCE_WRITE"));
	let account = $state("");
	let side = $state<"debit" | "credit">("debit");
	let amount = $state<number | null>(null);

	async function addLine() {
		await perform(() => {
			if (!account || !amount) throw new Error("LINE_INVALID|Pilih akun dan isi nominal.");
			return db.insert("mod_journal_lines", { journal_id: row.id, account_id: account, debit_minor: side === "debit" ? amount : 0, credit_minor: side === "credit" ? amount : 0 });
		}, { success: "Baris ditambahkan." });
		amount = null;
	}
</script>

<section class="rounded-lg border border-slate-200 bg-white p-4">
	<table class="w-full text-sm">
		<thead class="text-left text-xs text-slate-500"><tr><th class="py-1">Akun</th><th class="py-1 text-right">Debit</th><th class="py-1 text-right">Kredit</th>{#if editable}<th></th>{/if}</tr></thead>
		<tbody>
			{#each lines as l (l.id)}
				<tr class="border-t border-slate-100"><td class="py-2">{refLabel("mod_accounts", l.account_id)}</td><td class="py-2 text-right tabular-nums">{Number(l.debit_minor) ? rupiah(l.debit_minor) : ""}</td><td class="py-2 text-right tabular-nums">{Number(l.credit_minor) ? rupiah(l.credit_minor) : ""}</td>{#if editable}<td class="py-2 text-right"><button type="button" class="text-xs text-rose-700 hover:underline" onclick={() => db.remove("mod_journal_lines", l.id)}>Hapus</button></td>{/if}</tr>
			{:else}
				<tr><td colspan="3" class="py-6 text-center text-slate-500">Belum ada baris jurnal.</td></tr>
			{/each}
		</tbody>
		<tfoot><tr class="border-t-2 border-slate-300 font-semibold"><td class="pt-2">Total</td><td class="pt-2 text-right tabular-nums">{rupiah(debit)}</td><td class="pt-2 text-right tabular-nums">{rupiah(credit)}</td></tr></tfoot>
	</table>
	<div class="mt-3">
		{#if debit === credit && lines.length >= 2}<Banner tone="success">Seimbang — jurnal dapat diposting.</Banner>{:else}<Banner tone="warning">Belum seimbang: selisih {rupiah(Math.abs(debit - credit))}. Posting ditolak sampai debit = kredit.</Banner>{/if}
	</div>
	{#if editable}
		<div class="mt-4 grid gap-2 rounded-md bg-slate-50 p-3 sm:grid-cols-[1fr_auto_12rem_auto] sm:items-end">
			<label class="text-sm"><span class="mb-1 block font-medium">Akun</span><select bind:value={account} class="min-h-11 w-full rounded-md border border-slate-300 px-3"><option value="">— Pilih —</option>{#each db.all("mod_accounts") as a (a.id)}<option value={a.id}>{a.code} {a.name}</option>{/each}</select></label>
			<label class="text-sm"><span class="mb-1 block font-medium">Sisi</span><select bind:value={side} class="min-h-11 rounded-md border border-slate-300 px-3"><option value="debit">Debit</option><option value="credit">Kredit</option></select></label>
			<div class="text-sm"><span class="mb-1 block font-medium">Nominal</span><MoneyInput id="jl-amount" value={amount} onChange={(v) => (amount = v)} /></div>
			<Button variant="primary" icon="plus" onclick={addLine}>Tambah</Button>
		</div>
	{:else if row.status === "POSTED"}
		<p class="mt-3 text-xs text-slate-500">Jurnal terposting bersifat append-only; koreksi dengan tombol Balik jurnal.</p>
	{/if}
</section>
