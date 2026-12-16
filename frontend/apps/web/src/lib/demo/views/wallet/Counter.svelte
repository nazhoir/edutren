<script lang="ts">
	// Loket dompet: cari pemilik/kartu → lihat saldo & batas → isi saldo → bukti.
	import { dateTimeId, rupiah } from "../../core/format";
	import type { Row } from "../../core/types";
	import { runAction } from "../../data/api";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { holderName } from "../../data/titles";
	import { actionsFor } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import MoneyInput from "../../ui/form/MoneyInput.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let term = $state("");
	let walletId = $state<string | null>(null);
	let amount = $state<number | null>(null);
	let busy = $state(false);
	let receipt = $state<{ name: string; amount: number; balance: number; at: string } | null>(null);

	const query = createQuery(() => {
		if (!demo.can("FINANCE_WRITE")) throw new ApiError(403, "PERMISSION_DENIED", "Loket memerlukan izin FINANCE_WRITE (Kasir/Bendahara).");
		return scoped("mod_wallets");
	});

	const matches = $derived.by(() => {
		const q = term.trim().toLowerCase();
		if (q.length < 2) return [] as Row[];
		return scoped("mod_wallets").filter((w) => `${holderName(w.person_id, w.person_type)} ${String(w.card_uid)}`.toLowerCase().includes(q)).slice(0, 6);
	});
	const wallet = $derived(walletId ? db.get("mod_wallets", walletId) : undefined);
	const locked = $derived(wallet ? Number(wallet.pin_failed_count) >= 3 || !!wallet.pin_locked_until : false);
	const recent = $derived(wallet ? db.where("mod_wallet_transactions", (t) => t.wallet_id === wallet.id).slice(0, 5) : []);

	async function topup() {
		if (!wallet || !amount) return;
		busy = true;
		const action = actionsFor("mod_wallets").find((a) => a.key === "topup");
		if (!action) return;
		const res = await perform(() => runAction("mod_wallets", wallet.id, action, { amount_minor: amount, reference: "Top-up loket TU" }), { success: (r) => r.message });
		busy = false;
		if (res.ok) {
			receipt = { name: holderName(wallet.person_id, wallet.person_type), amount: amount ?? 0, balance: Number(res.value.row.balance_minor), at: new Date().toISOString() };
			amount = null;
		}
	}
</script>

<PageHeader title={view.label} description="Isi saldo tunai di loket; tempel kartu atau cari nama pemilik." icon="store" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]} />

<QueryView {query} skeleton="form">
	{#snippet children()}
		<div class="grid gap-4 lg:grid-cols-[1fr_22rem]">
			<section class="rounded-lg border border-slate-200 bg-white p-5">
				<label for="ct-search" class="text-sm font-medium text-slate-800">Kartu atau nama</label>
				<div class="relative mt-1">
					<Icon name="credit-card" size={17} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
					<input id="ct-search" bind:value={term} placeholder="Tempel kartu RFID / ketik nama" class="min-h-12 w-full rounded-md border border-slate-300 py-2 pr-3 pl-10 text-base" autocomplete="off" />
				</div>
				{#if matches.length && !wallet}
					<ul class="mt-2 divide-y divide-slate-100 rounded-md border border-slate-200">
						{#each matches as w (w.id)}<li><button type="button" class="flex w-full items-center justify-between px-3 py-2.5 text-left text-sm hover:bg-slate-50" onclick={() => { walletId = w.id; term = ""; receipt = null; }}><span>{holderName(w.person_id, w.person_type)} <span class="text-xs text-slate-500">· {w.card_uid}</span></span><StatusBadge value={w.status} /></button></li>{/each}
					</ul>
				{:else if term.trim().length >= 2 && !wallet}
					<p class="mt-2 text-sm text-slate-600">Kartu/nama tidak ditemukan. Pastikan dompet sudah dibuka di menu Dompet.</p>
				{/if}

				{#if wallet}
					<div class="mt-5 rounded-lg border border-slate-200 p-4">
						<div class="flex items-start justify-between gap-3">
							<div><p class="text-lg font-semibold">{holderName(wallet.person_id, wallet.person_type)}</p><p class="text-xs text-slate-500">Kartu {wallet.card_uid} · {wallet.person_type === "GTK" ? "GTK" : demo.terms.student}</p></div>
							<button type="button" class="text-sm text-teal-800 hover:underline" onclick={() => (walletId = null)}>Ganti</button>
						</div>
						<dl class="mt-4 grid grid-cols-3 gap-3 text-center">
							<div class="rounded-md bg-teal-50 p-3"><dt class="text-xs text-teal-800">Saldo</dt><dd class="text-lg font-semibold text-teal-900">{rupiah(wallet.balance_minor)}</dd></div>
							<div class="rounded-md bg-slate-50 p-3"><dt class="text-xs text-slate-500">Batas harian</dt><dd class="font-semibold">{rupiah(wallet.daily_limit_minor)}</dd></div>
							<div class="rounded-md bg-slate-50 p-3"><dt class="text-xs text-slate-500">Belanja hari ini</dt><dd class="font-semibold">{rupiah(wallet.spent_today_minor)}</dd></div>
						</dl>
						{#if wallet.status === "FROZEN"}<div class="mt-3"><Banner tone="danger" title="Dompet dibekukan">Isi saldo dan belanja ditolak sampai dompet diaktifkan kembali.</Banner></div>{/if}
						{#if locked}<div class="mt-3"><Banner tone="warning" title="PIN terkunci">{wallet.pin_failed_count}× salah PIN. Buka kunci dari detail dompet setelah verifikasi identitas.</Banner></div>{/if}
						<div class="mt-4">
							<p class="text-sm font-medium">Nominal isi saldo</p>
							<div class="mt-2 flex flex-wrap gap-2">{#each [20_000_00, 50_000_00, 100_000_00, 200_000_00] as preset}<button type="button" class="min-h-10 rounded-md border px-3 text-sm {amount === preset ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}" onclick={() => (amount = preset)}>{rupiah(preset)}</button>{/each}</div>
							<div class="mt-2"><MoneyInput id="ct-amount" value={amount} onChange={(v) => (amount = v)} /></div>
							<div class="mt-3 flex justify-end"><Button variant="primary" icon="plus" loading={busy} reason={wallet.status === "FROZEN" ? "Dompet dibekukan." : !amount ? "Isi nominal lebih dulu." : null} onclick={topup}>Isi saldo {amount ? rupiah(amount) : ""}</Button></div>
						</div>
					</div>
				{:else}
					<div class="mt-6 rounded-lg border border-dashed border-slate-300 p-8 text-center text-sm text-slate-600">Belum ada dompet dipilih.</div>
				{/if}
			</section>
			<aside class="space-y-4">
				{#if receipt}
					<section class="rounded-lg border border-emerald-200 bg-emerald-50 p-4 text-sm" aria-live="polite">
						<p class="font-semibold text-emerald-900">Bukti isi saldo</p>
						<dl class="mt-2 space-y-1 text-emerald-900"><div class="flex justify-between"><dt>Nama</dt><dd>{receipt.name}</dd></div><div class="flex justify-between"><dt>Nominal</dt><dd>{rupiah(receipt.amount)}</dd></div><div class="flex justify-between"><dt>Saldo akhir</dt><dd class="font-semibold">{rupiah(receipt.balance)}</dd></div><div class="flex justify-between"><dt>Waktu</dt><dd>{dateTimeId(receipt.at)}</dd></div></dl>
						<div class="mt-3"><Button size="sm" icon="printer" onclick={() => window.print()}>Cetak bukti</Button></div>
					</section>
				{/if}
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<h2 class="text-sm font-semibold">Transaksi terakhir</h2>
					{#if recent.length}
						<ul class="mt-2 divide-y divide-slate-100 text-sm">{#each recent as t (t.id)}<li class="flex justify-between py-2"><span><StatusBadge value={t.tx_type} /> <span class="text-xs text-slate-500">{dateTimeId(t.created_at)}</span></span><span class="tabular-nums {t.tx_type === 'DEBIT' || t.tx_type === 'TRANSFER_OUT' ? 'text-rose-700' : 'text-emerald-700'}">{t.tx_type === "DEBIT" || t.tx_type === "TRANSFER_OUT" ? "−" : "+"}{rupiah(t.amount_minor)}</span></li>{/each}</ul>
					{:else}<p class="mt-2 text-sm text-slate-600">Pilih dompet untuk melihat riwayat.</p>{/if}
				</section>
			</aside>
		</div>
	{/snippet}
</QueryView>
