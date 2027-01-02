<script lang="ts">
// Reports a transfer with its proof. Families use it for a bill, applicants for the form fee.
import type { PayToAccount } from "@edutren/api-client";
import { today } from "../../../../app/actionFields";
import { rupiah } from "../../../../shared/core/format";
import { controlClass } from "../../../../shared/ui/form/control";
import FileInput from "../../../../shared/ui/form/FileInput.svelte";
import MoneyInput from "../../../../shared/ui/form/MoneyInput.svelte";
import { Banner, Button } from "../../../../shared/ui/index";
import {
	PROOF_ACCEPT,
	type Transfer,
	transferBody,
	transferProblem,
} from "../../transfers";
import PayToAccounts from "./PayToAccounts.svelte";

interface Props {
	accounts: PayToAccount[];
	due: number;
	/** The fee of a form is paid at once; a bill may be paid in parts. */
	whole?: boolean;
	/** Who probably sent it: the owner of the account. */
	sender?: string;
	upload: (file: File) => Promise<string>;
	/** Throws with the message to show when it is refused. */
	send: (body: ReturnType<typeof transferBody>) => Promise<void>;
	onCancel?: () => void;
}
const {
	accounts,
	due,
	whole = false,
	sender = "",
	upload,
	send,
	onCancel,
}: Props = $props();

// svelte-ignore state_referenced_locally
let form = $state<Transfer>({
	account: accounts[0]?.id ?? "",
	amount: due,
	paidOn: today(),
	sender,
	proof: null,
	note: "",
});
let busy = $state(false);
let error = $state<string | null>(null);
const problem = $derived(transferProblem(form, due, today()));
const over = $derived(form.amount > due);

async function submit(event: SubmitEvent) {
	event.preventDefault();
	if (busy) return;
	if (problem) {
		error = problem;
		return;
	}
	busy = true;
	error = null;
	try {
		await send(transferBody(form));
	} catch (e) {
		error = e instanceof Error ? e.message : "Bukti transfer gagal dikirim.";
	} finally {
		busy = false;
	}
}
</script>

<form onsubmit={submit} novalidate class="space-y-4">
	{#if error}<Banner tone="danger">{error}</Banner>{/if}
	<PayToAccounts {accounts} value={form.account} onPick={(id) => (form.account = id)} />

	<div class="grid gap-4 sm:grid-cols-2">
		<div>
			{#if whole}
				<p class="mb-1.5 text-sm font-medium text-slate-800">Nominal transfer</p>
				<p class="text-xl font-semibold text-slate-900 tabular-nums">{rupiah(due)}</p>
			{:else}
				<label class="mb-1.5 block text-sm font-medium text-slate-800" for="transfer-amount">Nominal yang ditransfer</label>
				<MoneyInput id="transfer-amount" value={form.amount || null} onChange={(minor) => (form.amount = minor ?? 0)} invalid={over} describedBy="transfer-amount-note" />
				<p id="transfer-amount-note" class="mt-1 text-xs {over ? 'font-medium text-rose-700' : 'text-slate-600'}" aria-live="polite">
					{over
						? `Melebihi sisa tagihan ${rupiah(due)}.`
						: form.amount < due
							? `Dicicil; sisa tagihan ${rupiah(due - form.amount)}.`
							: "Melunasi tagihan ini."}
				</p>
			{/if}
		</div>
		<div>
			<label class="mb-1.5 block text-sm font-medium text-slate-800" for="transfer-date">Tanggal transfer</label>
			<input id="transfer-date" type="date" class={controlClass} max={today()} bind:value={form.paidOn} />
		</div>
	</div>
	<div>
		<label class="mb-1.5 block text-sm font-medium text-slate-800" for="transfer-sender">Nama pemilik rekening pengirim</label>
		<input id="transfer-sender" class={controlClass} maxlength="120" autocomplete="name" bind:value={form.sender} aria-describedby="transfer-sender-note" />
		<p id="transfer-sender-note" class="mt-1 text-xs text-slate-600">Sesuai nama di bukti transfer, supaya mudah dicocokkan.</p>
	</div>
	<div>
		<label class="mb-1.5 block text-sm font-medium text-slate-800" for="transfer-proof">Bukti transfer</label>
		<FileInput id="transfer-proof" value={form.proof} onChange={(ref) => (form.proof = ref)} {upload} accept={PROOF_ACCEPT} describedBy="transfer-proof-note" />
		<p id="transfer-proof-note" class="mt-1 text-xs text-slate-600">Tangkapan layar atau foto struk yang memperlihatkan nominal, tanggal, dan rekening tujuan.</p>
	</div>
	{#if !whole}
		<div>
			<label class="mb-1.5 block text-sm font-medium text-slate-800" for="transfer-note">Catatan (opsional)</label>
			<input id="transfer-note" class={controlClass} maxlength="300" autocomplete="off" bind:value={form.note} />
		</div>
	{/if}
	<p class="text-sm text-slate-700">Pembayaran tercatat setelah sekolah mencocokkannya dengan mutasi rekening. Anda dikabari hasilnya.</p>
	<div class="flex flex-wrap justify-end gap-2">
		{#if onCancel}<Button onclick={onCancel} disabled={busy}>Batal</Button>{/if}
		<Button type="submit" variant="primary" loading={busy} reason={problem}>Kirim bukti transfer</Button>
	</div>
</form>
