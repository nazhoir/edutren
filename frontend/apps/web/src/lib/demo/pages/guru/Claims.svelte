<script lang="ts">
	// Klaim biaya saya: ajukan dengan foto nota (deteksi duplikat SHA-256), pantau status persetujuan/pembayaran.
	import { dateId, rupiah } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import FileInput from "../../ui/form/FileInput.svelte";
	import MoneyInput from "../../ui/form/MoneyInput.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	const me = db.persona.teacherEmployeeId;
	let open = $state(false);
	let amount = $state<number | null>(null);
	let receipt = $state<string | null>(null);
	let number = $state("");
	let note = $state("");
	let errors = $state<Record<string, string>>({});
	const query = createQuery(() => db.where("mod_expense_claims", (c) => c.employee_id === me).sort((a, b) => String(b.created_at).localeCompare(String(a.created_at))));

	async function submit() {
		const e: Record<string, string> = {};
		if (!amount) e.amount = "Nominal wajib diisi.";
		if (!receipt) e.receipt = "Foto nota wajib diunggah.";
		if (number && db.first("mod_expense_claims", (c) => c.receipt_number === number)) e.receipt = "Nota dengan nomor ini sudah pernah diklaim (DUPLICATE_RECEIPT).";
		if (!note.trim()) e.note = "Keperluan wajib diisi.";
		errors = e;
		if (Object.keys(e).length) return;
		const res = await perform(() => {
			const claim = db.insert("mod_expense_claims", { employee_id: me, amount_minor: amount, receipt_key: receipt, receipt_number: number || null, note, status: "PENDING" });
			db.insert("mod_approval_requests", { module_code: "expenses", entity_id: claim.id, stage: "EXPENSE_CLAIM", status: "PENDING", requester_id: db.persona.teacherUserId, current_step: 1, category_id: db.first("mod_approval_categories", (c) => c.code === "EXPENSE_CLAIM")?.id ?? null });
			return claim;
		}, { success: "Klaim diajukan; menunggu persetujuan kepala sekolah." });
		if (res.ok) {
			open = false;
			amount = null;
			receipt = null;
			number = "";
			note = "";
		}
	}
</script>

<PageHeader title="Klaim biaya" description="Penggantian biaya kegiatan sekolah. Dibayar tunai oleh bendahara atau lewat slip gaji." icon="wallet-card" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Klaim biaya" }]}>
	{#snippet actions()}<Button variant="primary" icon="plus" onclick={() => (open = true)}>Ajukan klaim</Button>{/snippet}
</PageHeader>

<QueryView {query} skeleton="list" emptyTitle="Belum ada klaim" emptyDescription="Ajukan klaim dengan melampirkan foto nota.">
	{#snippet children(rows)}
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each rows as c (c.id)}
				<li class="flex flex-wrap items-center gap-3 px-4 py-3 text-sm">
					<span class="min-w-0 flex-1"><span class="block font-medium">{c.note}</span><span class="text-xs text-slate-500">{dateId(c.created_at)} · nota {c.receipt_number ?? "—"}</span></span>
					<span class="font-semibold tabular-nums">{rupiah(c.amount_minor)}</span>
					<StatusBadge value={c.status} />
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>

<Dialog {open} title="Ajukan klaim biaya" onClose={() => (open = false)}>
	<div class="space-y-3">
		<div><label class="mb-1 block text-sm font-medium" for="cl-amount">Nominal *</label><MoneyInput id="cl-amount" value={amount} onChange={(v) => (amount = v)} invalid={!!errors.amount} />{#if errors.amount}<p class="mt-1 text-xs text-rose-700">{errors.amount}</p>{/if}</div>
		<div><label class="mb-1 block text-sm font-medium" for="cl-receipt">Foto nota *</label><FileInput id="cl-receipt" value={receipt} onChange={(v) => (receipt = v)} accept="image/*,application/pdf" invalid={!!errors.receipt} />{#if errors.receipt}<p class="mt-1 text-xs text-rose-700">{errors.receipt}</p>{/if}</div>
		<label class="block text-sm"><span class="mb-1 block font-medium">Nomor nota</span><input bind:value={number} class="min-h-11 w-full rounded-md border border-slate-300 px-3" placeholder="mis. NT-123456" /></label>
		<label class="block text-sm"><span class="mb-1 block font-medium">Keperluan *</span><textarea bind:value={note} rows="2" class="w-full rounded-md border px-3 py-2 {errors.note ? 'border-rose-400' : 'border-slate-300'}"></textarea></label>
		<Banner tone="info">Nota yang sama (SHA-256 berkas) tidak dapat diklaim dua kali.</Banner>
	</div>
	{#snippet footer()}<Button onclick={() => (open = false)}>Batal</Button><Button variant="primary" icon="send" onclick={submit}>Ajukan</Button>{/snippet}
</Dialog>
