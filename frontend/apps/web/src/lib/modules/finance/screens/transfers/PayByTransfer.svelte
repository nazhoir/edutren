<script lang="ts">
// A family pays a bill by bank transfer and sends the proof from the portal.
import type { PayToAccount } from "@edutren/api-client";
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import type { ActionPanelProps } from "../../../../app/actions";
import { fileBody } from "../../../../app/data/privateFile";
import { rupiah } from "../../../../shared/core/format";
import { Banner, Button, Dialog } from "../../../../shared/ui/index";
import type { transferBody } from "../../transfers";
import TransferForm from "./TransferForm.svelte";

const {
	row,
	onClose,
	onDone,
	base = "/api/v1/portal/invoicing",
}: ActionPanelProps & { base?: string } = $props();

const path = $derived(`${base}/${encodeURIComponent(String(row.id))}`);
const due = $derived(
	Math.max(0, Number(row.total_minor ?? 0) - Number(row.paid_minor ?? 0)),
);
let accounts = $state<PayToAccount[] | null>(null);
let unread = $state<string | null>(null);

async function load() {
	unread = null;
	try {
		accounts = await session.client.api<PayToAccount[]>(
			`${base}/payment-accounts`,
		);
	} catch (e) {
		unread = e instanceof Error ? e.message : "Rekening sekolah gagal dibaca.";
	}
}
onMount(() => void load());

async function upload(file: File): Promise<string> {
	const { data: stored } = await session.client.apiWrite<{ id: string }>(
		`${path}/transfer-proof`,
		{ method: "POST", body: JSON.stringify(await fileBody(file)) },
	);
	return `file:${stored.id}`;
}

async function send(body: ReturnType<typeof transferBody>) {
	await session.client.apiWrite(`${path}/transfers`, {
		method: "POST",
		body: JSON.stringify(body),
	});
	onDone(
		`Bukti transfer ${rupiah(body.amount_minor)} terkirim. Tagihan berubah setelah sekolah memeriksanya.`,
	);
}
</script>

<Dialog
	open
	title="Bayar lewat transfer"
	description={[row.student_name, row.title, row.invoice_number].filter(Boolean).join(" · ")}
	{onClose}
>
	{#if unread}
		<ErrorState message={unread} onRetry={() => void load()} />
	{:else if !accounts}
		<LoadingState label="Memuat rekening sekolah…" />
	{:else if accounts.length === 0}
		<Banner tone="info">Sekolah belum menampilkan rekening untuk transfer. Bayar di loket, atau hubungi bagian keuangan.</Banner>
		<div class="mt-4 flex justify-end"><Button onclick={onClose}>Tutup</Button></div>
	{:else}
		<div class="space-y-4">
			{#if row.transfer_status === "REJECTED"}
				<Banner tone="warning">Bukti sebelumnya belum diterima: {row.transfer_note}</Banner>
			{/if}
			<p class="flex items-baseline justify-between gap-3 text-sm text-slate-700">
				Sisa tagihan
				<strong class="text-xl text-slate-900 tabular-nums">{rupiah(due)}</strong>
			</p>
			<TransferForm {accounts} {due} sender={session.userName ?? ""} {upload} {send} onCancel={onClose} />
		</div>
	{/if}
</Dialog>
