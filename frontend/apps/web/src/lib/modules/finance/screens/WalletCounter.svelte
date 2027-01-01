<script lang="ts">
// Wallet top-up & withdrawal counter wired to `/api/v1/wallet`.
import { onDestroy, onMount } from "svelte";
import { session } from "#lib";
import { enumLabel, rupiah } from "../../../shared/core/format";
import {
	Banner,
	Button,
	EmptyState,
	PageHeader,
	StatusBadge,
} from "../../../shared/ui/index";
import { controlMonoClass, searchClass } from "../../../shared/ui/form/control";
import MoneyInput from "../../../shared/ui/form/MoneyInput.svelte";
import { viewHref } from "../../../app/viewSlugs";

interface WalletItem {
	id: string;
	person_id: string;
	person_name?: string | null;
	person_type: string;
	institution_name?: string | null;
	balance_minor: number;
	card_uid?: string | null;
	status: string;
}

const { code }: { code: string; viewKey: string } = $props();

let wallets = $state<WalletItem[]>([]);
let nextCursor = $state<string | null>(null);
let selectedId = $state<string | null>(null);
let query = $state("");
let amount = $state<number | null>(null);
let cardUid = $state("");
let pin = $state("");
let loading = $state(true);
let loadingMore = $state(false);
let busy = $state(false);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);

/** Name of the owner; a wallet without one still has its card number. */
const ownerOf = (w: WalletItem) =>
	w.person_name || w.card_uid || "Pemilik tidak dikenal";
const ownerKind = (w: WalletItem) =>
	[
		w.person_type === "GTK" ? "Guru & pegawai" : enumLabel(w.person_type),
		w.institution_name,
	]
		.filter(Boolean)
		.join(" · ");
const selected = $derived(wallets.find((w) => w.id === selectedId) ?? null);
const short = $derived(Boolean(selected && amount && amount > selected.balance_minor));
const frozen = $derived(selected && selected.status !== "ACTIVE" ? "Dompet ini sedang dibekukan" : null);
const totalBalance = $derived(wallets.reduce((sum, w) => sum + (w.balance_minor ?? 0), 0));

let searchTimer: ReturnType<typeof setTimeout> | undefined;
onDestroy(() => clearTimeout(searchTimer));
function onSearch() {
	clearTimeout(searchTimer);
	searchTimer = setTimeout(() => void load(), 250);
}

let loadSeq = 0;
async function load(more = false) {
	const seq = ++loadSeq;
	if (more) {
		if (!nextCursor || loadingMore) return;
		loadingMore = true;
	} else {
		loading = true;
		error = null;
	}
	try {
		const qs = new URLSearchParams({ limit: "100" });
		if (query.trim()) qs.set("q", query.trim());
		if (more && nextCursor) qs.set("cursor", nextCursor);
		const res = await session.client.apiList<{
			data?: WalletItem[];
			meta?: { next_cursor?: string | null };
		}>("/wallet", qs.toString());
		if (seq !== loadSeq) return;
		const items = Array.isArray(res?.data) ? res.data : [];
		wallets = more ? [...wallets, ...items] : items;
		nextCursor = res?.meta?.next_cursor ?? null;
		if (!wallets.some((w) => w.id === selectedId)) {
			selectedId = wallets[0]?.id ?? null;
			cardUid = wallets[0]?.card_uid ?? "";
		}
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat data dompet.";
	} finally {
		if (seq === loadSeq) {
			loading = false;
			loadingMore = false;
		}
	}
}

async function submit(kind: "topup" | "debit") {
	if (!selected) return;
	if (!amount) {
		error = "Masukkan nominal lebih besar dari 0.";
		return;
	}
	const amountMinor = amount;
	busy = true;
	error = null;
	notice = null;
	try {
		const body =
			kind === "topup"
				? { amount_minor: amountMinor }
				: {
						amount_minor: amountMinor,
						card_uid: cardUid.trim() || undefined,
						pin: pin.trim() || undefined,
					};
		await session.client.apiWrite(`/wallet/${encodeURIComponent(selected.id)}/${kind}`, {
			method: "POST",
			body: JSON.stringify(body),
		});
		notice =
			kind === "topup"
				? `Isi saldo ${rupiah(amountMinor)} berhasil.`
				: `Penarikan ${rupiah(amountMinor)} berhasil.`;
		amount = null;
		pin = "";
		await load();
	} catch (e) {
		error = e instanceof Error ? e.message : "Transaksi dompet gagal.";
	} finally {
		busy = false;
	}
}

onMount(() => void load());
</script>

<div class="space-y-4">
	<PageHeader
		title="Loket isi saldo &amp; uang saku"
		description="Terima uang untuk mengisi dompet, atau cairkan saldonya. Dompet dari semua lembaga Yayasan bisa dilayani di sini."
		icon="wallet"
	>
		{#snippet actions()}
			<Button size="sm" variant="secondary" icon="refresh" onclick={() => void load()}>Muat ulang</Button>
			<Button size="sm" variant="secondary" href={viewHref(code, "dompet")}>Kelola semua dompet</Button>
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	<div class="grid gap-3 sm:grid-cols-2">
		<div class="rounded-lg border border-slate-200 bg-white p-3">
			<p class="text-xs text-slate-600">{query.trim() ? "Dompet yang cocok" : "Total akun dompet"}</p>
			<p class="text-2xl font-semibold text-slate-900">{wallets.length}{nextCursor ? "+" : ""}</p>
		</div>
		<div class="rounded-lg border border-teal-200 bg-teal-50/70 p-3">
			<p class="text-xs text-teal-800">{nextCursor ? "Saldo dompet yang tampil" : "Total saldo"}</p>
			<p class="text-2xl font-semibold text-teal-950">{rupiah(totalBalance)}</p>
		</div>
	</div>

	<div class="grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,22rem)]">
		<section class="rounded-xl border border-slate-200 bg-white p-4">
			<input type="search" aria-label="Cari dompet" bind:value={query} oninput={onSearch} placeholder="Cari nama pemilik atau nomor kartu…" class="{searchClass} pl-3" />
			{#if loading}
				<p class="py-8 text-center text-sm text-slate-500">Memuat dompet…</p>
			{:else if wallets.length === 0}
				<EmptyState
					icon="wallet"
					title={query.trim() ? "Dompet tidak ditemukan" : "Belum ada dompet"}
					description={query.trim() ? `Tidak ada pemilik atau kartu yang memuat "${query.trim()}".` : "Buka dompet lebih dulu lewat tombol Kelola semua dompet."}
				/>
			{:else}
				<ul class="mt-3 max-h-[28rem] divide-y divide-slate-100 overflow-y-auto rounded-lg border border-slate-200">
					{#each wallets as w (w.id)}
						<li>
							<button
								type="button"
								onclick={() => {
									selectedId = w.id;
									cardUid = w.card_uid ?? "";
								}}
								class="flex w-full items-center justify-between gap-2 px-3 py-2.5 text-left transition {selectedId === w.id ? 'bg-teal-50' : 'hover:bg-slate-50'}"
							>
								<div class="min-w-0">
									<p class="truncate text-sm font-semibold text-slate-900">{ownerOf(w)}</p>
									<p class="truncate text-xs text-slate-600">
										{ownerKind(w)}{#if w.card_uid} · <span class="font-mono">{w.card_uid}</span>{/if}
									</p>
								</div>
								<div class="text-right">
									<p class="text-sm font-semibold text-teal-900">{rupiah(w.balance_minor)}</p>
									<StatusBadge value={w.status} />
								</div>
							</button>
						</li>
					{/each}
				</ul>
				{#if nextCursor}
					<div class="mt-2 flex justify-center">
						<Button size="sm" variant="secondary" loading={loadingMore} onclick={() => void load(true)}>
							Muat lebih banyak
						</Button>
					</div>
				{/if}
			{/if}
		</section>

		<section class="rounded-xl border border-slate-200 bg-white p-4">
			<h2 class="text-base font-semibold text-slate-900">Transaksi loket</h2>
			{#if selected}
				<div class="mt-2 rounded-lg bg-slate-50 p-3 text-xs">
					<p class="text-sm font-semibold text-slate-900">{ownerOf(selected)}</p>
					<p class="text-slate-600">{ownerKind(selected)}{#if selected.card_uid} · <span class="font-mono">{selected.card_uid}</span>{/if}</p>
					<p class="mt-1 text-lg font-bold text-teal-900">{rupiah(selected.balance_minor)}</p>
				</div>
				<div class="mt-3 space-y-2.5">
					<div class="text-xs">
						<label class="mb-1 block font-medium text-slate-700" for="counter-amount">Nominal</label>
						<MoneyInput id="counter-amount" value={amount} onChange={(minor) => (amount = minor)} placeholder="50.000" describedBy="counter-left" />
						{#if amount}
							<p id="counter-left" class="mt-1 text-slate-600" aria-live="polite">
								{#if short}
									Saldo kurang {rupiah(amount - selected.balance_minor)} untuk ditarik. Setelah diisi, saldonya {rupiah(selected.balance_minor + amount)}.
								{:else}
									Setelah diisi {rupiah(selected.balance_minor + amount)}, setelah ditarik {rupiah(selected.balance_minor - amount)}.
								{/if}
							</p>
						{/if}
					</div>
					<label class="block text-xs">
						<span class="mb-1 block font-medium text-slate-700">Nomor kartu (dipakai saat penarikan)</span>
						<input class={controlMonoClass} placeholder="Tempelkan kartu pada pembaca" bind:value={cardUid} />
					</label>
					<label class="block text-xs">
						<span class="mb-1 block font-medium text-slate-700">PIN (bila diperlukan)</span>
						<input class={controlMonoClass} type="password" inputmode="numeric" maxlength="6" placeholder="4–6 digit" bind:value={pin} />
					</label>
					<div class="grid grid-cols-2 gap-2 pt-1">
						<Button variant="primary" loading={busy} reason={frozen} onclick={() => void submit("topup")}>Isi saldo</Button>
						<Button variant="danger" loading={busy} reason={frozen ?? (short ? "Saldo dompet kurang" : null)} onclick={() => void submit("debit")}>Tarik saldo</Button>
					</div>
				</div>
			{:else}
				<p class="mt-2 text-sm text-slate-500">Pilih salah satu akun dompet di sebelah kiri.</p>
			{/if}
		</section>
	</div>
</div>
