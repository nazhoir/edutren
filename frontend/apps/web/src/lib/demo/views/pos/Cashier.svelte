<script lang="ts">
	// Layar kasir toko/koperasi/kantin: pilih outlet, shift wajib terbuka, katalog produk outlet, keranjang,
	// metode bayar (tunai/QRIS/kartu dompet/sidik jari), batas belanja harian santri, mode luring.
	import { rupiah } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { holderName } from "../../data/titles";
	import { adminUser } from "../../state/persona";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import MoneyInput from "../../ui/form/MoneyInput.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QrCode from "../../ui/QrCode.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	type Method = "CASH" | "QRIS" | "WALLET_CARD" | "WALLET_FINGERPRINT";

	let search = $state("");
	let cart = $state<{ item: Row; qty: number }[]>([]);
	let method = $state<Method>("CASH");
	let cash = $state<number | null>(null);
	let cardUid = $state("");
	let offline = $state(false);
	let paying = $state(false);
	let error = $state<string | null>(null);
	let receipt = $state<{ number: string; total: number; method: Method; change: number; queued: boolean } | null>(null);
	let outletId = $state("");
	let openingCash = $state<number | null>(200_000_00);

	const outlets = $derived(scoped("pos_outlets", (o) => o.status === "OPEN"));
	const outlet = $derived(outlets.find((o) => o.id === outletId) ?? outlets[0]);
	const shift = $derived(outlet ? db.first("pos_shifts", (s) => s.outlet_id === outlet.id && s.status === "OPEN") : undefined);
	const query = createQuery(() => {
		if (!demo.can("STORE_SELL")) throw new ApiError(403, "PERMISSION_DENIED", "Layar kasir hanya untuk peran Kasir Toko/Pengelola Toko (izin STORE_SELL), terpisah dari keuangan sekolah.");
		if (!outlet) return [];
		return db.where("pos_products", (p) => p.outlet_id === outlet.id && p.status === "ACTIVE");
	}, { isEmpty: (rows) => rows.length === 0 });
	const stockOf = (item: Row) => Number(item.stock_qty ?? 0);
	const priceOf = (item: Row) => Number(item.price_minor ?? 0);
	const total = $derived(cart.reduce((s, l) => s + l.qty * priceOf(l.item), 0));
	const queued = $derived(db.count("mod_pos_sales", (s) => !s.synced_at));
	const walletByCard = $derived(cardUid.trim() ? db.first("mod_wallets", (w) => String(w.card_uid).toLowerCase() === cardUid.trim().toLowerCase() || holderName(w.person_id, w.person_type).toLowerCase().includes(cardUid.trim().toLowerCase())) : undefined);

	function add(item: Row) {
		const existing = cart.find((l) => l.item.id === item.id);
		if (existing && existing.qty >= stockOf(item)) return demo.toast("Stok tidak cukup", "warning", `${String(item.name)} tersisa ${stockOf(item)}.`);
		cart = existing ? cart.map((l) => (l.item.id === item.id ? { ...l, qty: l.qty + 1 } : l)) : [...cart, { item, qty: 1 }];
	}

	function setQty(id: string, qty: number) {
		cart = qty <= 0 ? cart.filter((l) => l.item.id !== id) : cart.map((l) => (l.item.id === id ? { ...l, qty } : l));
	}

	async function openShift() {
		if (!outlet) return;
		await perform(() => db.insert("pos_shifts", { scope_type: "INSTITUTION", scope_id: outlet.scope_id, outlet_id: outlet.id, cashier_user_id: adminUser()?.id ?? db.persona.adminUserId, opened_at: new Date().toISOString(), closed_at: null, opening_cash_minor: openingCash ?? 0, sales_total_minor: 0, expected_cash_minor: openingCash ?? 0, closing_cash_minor: null, difference_minor: null, deposited_minor: null, status: "OPEN" }), { success: `Shift ${String(outlet.name)} dibuka dengan kas awal ${rupiah(openingCash ?? 0)}.` });
	}

	async function pay() {
		error = null;
		if (!shift) return (error = "Buka shift kasir lebih dulu (SHIFT_NOT_OPEN).");
		if (method === "CASH" && (cash ?? 0) < total) return (error = "Uang diterima kurang dari total.");
		let wallet: Row | undefined;
		if (method === "WALLET_CARD" || method === "WALLET_FINGERPRINT") {
			wallet = walletByCard;
			if (!wallet) return (error = method === "WALLET_CARD" ? "Kartu tidak dikenali. Tempel ulang atau gunakan metode lain." : "Sidik jari tidak cocok (3 percobaan tersisa).");
			if (wallet.status === "FROZEN") return (error = "Dompet dibekukan (WALLET_FROZEN).");
			if (Number(wallet.balance_minor) < total) return (error = `Saldo tidak cukup (INSUFFICIENT_BALANCE): saldo ${rupiah(wallet.balance_minor)}.`);
			if (Number(wallet.spent_today_minor) + total > Number(wallet.daily_limit_minor)) return (error = `Melebihi batas harian (DAILY_LIMIT_EXCEEDED): sisa ${rupiah(Number(wallet.daily_limit_minor) - Number(wallet.spent_today_minor))}.`);
		}
		paying = true;
		const res = await perform(() => {
			const number = `POS/2026/${String(db.count("mod_pos_sales") + 1).padStart(5, "0")}`;
			const sale = db.insert("mod_pos_sales", { scope_type: "INSTITUTION", scope_id: outlet?.scope_id, sale_number: number, payment_method: method, total_minor: total, client_nonce: db.newId(), synced_at: offline ? null : new Date().toISOString(), status: "COMPLETED", outlet_id: outlet?.id ?? null, shift_id: shift?.id ?? null, buyer_name: wallet ? holderName(wallet.person_id, wallet.person_type) : null });
			for (const l of cart) {
				db.insert("mod_pos_sale_items", { sale_id: sale.id, item_id: null, quantity: l.qty, price_minor: priceOf(l.item), item_name: l.item.name, product_id: l.item.id });
				db.update("pos_products", l.item.id, { stock_qty: Number(l.item.stock_qty ?? 0) - l.qty });
				db.insert("pos_stock_moves", { scope_type: "INSTITUTION", scope_id: l.item.scope_id, product_id: l.item.id, moved_at: new Date().toISOString(), kind: "PENJUALAN", quantity: -l.qty, reference: number, note: null });
			}
			if (shift) db.update("pos_shifts", shift.id, { sales_total_minor: Number(shift.sales_total_minor ?? 0) + total, expected_cash_minor: Number(shift.expected_cash_minor ?? 0) + (method === "CASH" ? total : 0) });
			if (wallet) {
				db.update("mod_wallets", wallet.id, { balance_minor: Number(wallet.balance_minor) - total, spent_today_minor: Number(wallet.spent_today_minor) + total });
				db.insert("mod_wallet_transactions", { wallet_id: wallet.id, tx_type: "DEBIT", amount_minor: total, reference: `${String(outlet?.name ?? "Toko")} · ${number}` });
			}
			return { number, total, method, change: method === "CASH" ? (cash ?? 0) - total : 0, queued: offline };
		}, { success: offline ? "Transaksi disimpan luring; akan disinkronkan." : "Pembayaran berhasil." });
		paying = false;
		if (res.ok) {
			receipt = res.value;
			cart = [];
			cash = null;
			cardUid = "";
		}
	}

	function syncNow() {
		for (const s of db.where("mod_pos_sales", (x) => !x.synced_at)) db.update("mod_pos_sales", s.id, { synced_at: new Date().toISOString() });
		demo.toast("Antrean luring tersinkron", "success");
	}
</script>

<PageHeader title={view.label} description="Kasir toko/koperasi/kantin lembaga aktif: tunai, QRIS, kartu dompet, atau sidik jari. Uang shift disetor ke bendahara." icon="cart" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}
		<label class="flex min-h-11 items-center gap-2 rounded-md border border-slate-300 bg-white px-3 text-sm"><input type="checkbox" bind:checked={offline} class="size-4 accent-teal-700" />Mode luring</label>
		{#if queued}<Button icon="refresh" onclick={syncNow} reason={offline ? "Matikan mode luring untuk sinkron." : null}>Sinkron ({queued})</Button>{/if}
	{/snippet}
</PageHeader>

<div class="mb-3 flex flex-wrap items-center gap-2">
	<label class="sr-only" for="pos-outlet">Outlet</label>
	<select id="pos-outlet" value={outlet?.id ?? ""} onchange={(e) => { outletId = (e.currentTarget as HTMLSelectElement).value; cart = []; }} class="min-h-11 min-w-0 flex-1 rounded-md border border-slate-300 bg-white px-3 text-sm sm:flex-none">{#each outlets as o (o.id)}<option value={o.id}>{o.name}</option>{/each}</select>
	{#if shift}<span class="rounded-full bg-emerald-50 px-3 py-1 text-xs font-medium text-emerald-900 ring-1 ring-emerald-200">Shift dibuka {new Date(String(shift.opened_at)).toLocaleTimeString("id-ID", { hour: "2-digit", minute: "2-digit", timeZone: "Asia/Jakarta" })} · penjualan {rupiah(shift.sales_total_minor)}</span><Button size="sm" href="/demo/admin/modules/{module.code}/shift/{shift.id}">Tutup shift & setor</Button>{/if}
</div>
{#if outlet && !shift}
	<div class="mb-3"><Banner tone="warning" title="Shift belum dibuka">
		<div class="mt-2 flex flex-wrap items-end gap-2"><div><label class="text-xs font-medium" for="pos-open">Kas awal di laci</label><MoneyInput id="pos-open" value={openingCash} onChange={(v) => (openingCash = v)} /></div><Button variant="primary" icon="play" onclick={openShift}>Buka shift</Button></div>
	</Banner></div>
{/if}
{#if offline}<div class="mb-3"><Banner tone="warning" icon="wifi-off" title="Mode luring">Transaksi disimpan di perangkat dengan nonce unik dan dikirim saat koneksi pulih (tidak tercatat ganda).</Banner></div>{/if}

<QueryView {query} skeleton="cards" emptyIcon="store" emptyTitle={outlet ? "Belum ada produk di outlet ini" : `Belum ada toko di ${demo.unitName}`} emptyDescription={outlet ? "Tambahkan produk dan stok awal lewat menu Produk." : "Toko/koperasi/kantin dibuka lewat menu Outlet; data tiap lembaga terpisah."}>
	{#snippet children(items)}
		<div class="grid gap-4 lg:grid-cols-[1fr_24rem]">
			<section>
				<div class="relative mb-3"><Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" /><input type="search" bind:value={search} placeholder="Cari produk / pindai barcode" aria-label="Cari produk" class="min-h-11 w-full rounded-md border border-slate-300 py-2 pr-3 pl-9 text-sm" /></div>
				<ul class="grid grid-cols-2 gap-2 sm:grid-cols-3 xl:grid-cols-4">
					{#each items.filter((i) => `${String(i.name)} ${String(i.sku)} ${String(i.barcode ?? "")}`.toLowerCase().includes(search.toLowerCase())) as item (item.id)}
						{@const stock = stockOf(item)}
						<li>
							<button type="button" class="flex h-full w-full flex-col rounded-lg border bg-white p-3 text-left transition-colors {stock === 0 ? 'cursor-not-allowed border-slate-200 opacity-50' : 'border-slate-200 hover:border-teal-400'}" disabled={stock === 0} onclick={() => add(item)} aria-label="Tambah {item.name}">
								<span class="text-sm font-medium text-slate-900">{item.name}</span>
								<span class="mt-auto pt-2 text-sm font-semibold text-teal-800">{rupiah(priceOf(item))}</span>
								<span class="text-xs {stock === 0 ? 'text-rose-700' : stock < 10 ? 'text-amber-700' : 'text-slate-500'}">{stock === 0 ? "Stok habis" : `Stok ${stock} ${item.unit}`}</span>
							</button>
						</li>
					{/each}
				</ul>
			</section>
			<aside class="flex flex-col rounded-lg border border-slate-200 bg-white">
				<h2 class="border-b border-slate-200 px-4 py-3 text-sm font-semibold">Keranjang</h2>
				<ul class="min-h-32 flex-1 divide-y divide-slate-100 px-4">
					{#each cart as line (line.item.id)}
						<li class="flex items-center gap-2 py-2.5 text-sm">
							<span class="flex-1"><span class="block font-medium">{line.item.name}</span><span class="text-xs text-slate-500">{rupiah(priceOf(line.item))}</span></span>
							<button type="button" class="grid size-8 place-items-center rounded border border-slate-300" aria-label="Kurangi {line.item.name}" onclick={() => setQty(line.item.id, line.qty - 1)}><Icon name="minus" size={14} /></button>
							<span class="w-6 text-center tabular-nums" aria-live="polite">{line.qty}</span>
							<button type="button" class="grid size-8 place-items-center rounded border border-slate-300" aria-label="Tambah {line.item.name}" onclick={() => add(line.item)}><Icon name="plus" size={14} /></button>
						</li>
					{:else}
						<li class="py-8 text-center text-sm text-slate-500">Keranjang kosong. Pilih barang di sebelah kiri.</li>
					{/each}
				</ul>
				<div class="space-y-3 border-t border-slate-200 p-4">
					<div class="flex justify-between text-base font-semibold"><span>Total</span><span class="tabular-nums">{rupiah(total)}</span></div>
					<fieldset><legend class="sr-only">Metode bayar</legend>
						<div class="grid grid-cols-2 gap-2">
							{#each [["CASH", "Tunai", "banknote"], ["QRIS", "QRIS", "qr"], ["WALLET_CARD", "Kartu", "credit-card"], ["WALLET_FINGERPRINT", "Sidik jari", "fingerprint"]] as [value, label, icon]}
								<label class="flex min-h-11 cursor-pointer items-center gap-2 rounded-md border px-3 text-sm {method === value ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}"><input type="radio" name="method" class="sr-only" checked={method === value} onchange={() => { method = value as Method; error = null; }} /><Icon name={icon} size={16} />{label}</label>
							{/each}
						</div>
					</fieldset>
					{#if method === "CASH"}
						<div><label class="text-sm font-medium" for="pos-cash">Uang diterima</label><div class="mt-1"><MoneyInput id="pos-cash" value={cash} onChange={(v) => (cash = v)} /></div>{#if cash && cash >= total && total}<p class="mt-1 text-sm text-emerald-700">Kembalian {rupiah(cash - total)}</p>{/if}</div>
					{:else if method === "QRIS"}
						<div class="flex flex-col items-center gap-2 rounded-md bg-slate-50 p-3"><QrCode value="QRIS:{total}" size={140} label="QRIS pembayaran" /><p class="text-xs text-slate-600">Pindai dengan aplikasi bank/e-wallet. Status diperbarui otomatis.</p></div>
					{:else}
						<div><label class="text-sm font-medium" for="pos-card">{method === "WALLET_CARD" ? "Tempel kartu (UID)" : "Tempelkan jari (simulasi: ketik nama)"}</label><input id="pos-card" bind:value={cardUid} placeholder={method === "WALLET_CARD" ? "04A1B2…" : "Nama pemilik"} class="mt-1 min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />{#if walletByCard}<p class="mt-1 text-xs text-slate-600">{holderName(walletByCard.person_id, walletByCard.person_type)} · saldo {rupiah(walletByCard.balance_minor)} · sisa batas {rupiah(Number(walletByCard.daily_limit_minor) - Number(walletByCard.spent_today_minor))}</p>{/if}</div>
					{/if}
					{#if error}<Banner tone="danger">{error}</Banner>{/if}
					<Button variant="primary" full icon="check" loading={paying} reason={!shift ? "Buka shift kasir lebih dulu." : cart.length === 0 ? "Keranjang kosong." : null} onclick={pay}>Bayar {rupiah(total)}</Button>
				</div>
			</aside>
		</div>
	{/snippet}
</QueryView>

<Dialog open={!!receipt} title="Struk penjualan" size="sm" onClose={() => (receipt = null)}>
	{#if receipt}
		<dl class="space-y-1 text-sm">
			<div class="flex justify-between"><dt>Nomor</dt><dd class="font-mono">{receipt.number}</dd></div>
			<div class="flex justify-between"><dt>Total</dt><dd class="font-semibold">{rupiah(receipt.total)}</dd></div>
			<div class="flex justify-between"><dt>Metode</dt><dd>{receipt.method}</dd></div>
			{#if receipt.change}<div class="flex justify-between"><dt>Kembalian</dt><dd>{rupiah(receipt.change)}</dd></div>{/if}
			<div class="flex justify-between"><dt>Status</dt><dd>{receipt.queued ? "Antre sinkron" : "Tersinkron"}</dd></div>
		</dl>
	{/if}
	{#snippet footer()}<Button icon="printer" onclick={() => window.print()}>Cetak</Button><Button variant="primary" onclick={() => (receipt = null)}>Transaksi baru</Button>{/snippet}
</Dialog>
