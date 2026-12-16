<script lang="ts">
	// Alur bayar tagihan oleh wali: nominal (boleh sebagian) → metode → instruksi/konfirmasi → hasil.
	// Hasil dapat disimulasikan: berhasil, menunggu, kedaluwarsa, gagal; dompet memeriksa PIN, saldo, batas.
	import { dateTimeId, rupiah } from "../core/format";
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import { walletOf } from "../data/scope";
	import { perform } from "../state/query.svelte";
	import Banner from "../ui/Banner.svelte";
	import Button from "../ui/Button.svelte";
	import Dialog from "../ui/Dialog.svelte";
	import MoneyInput from "../ui/form/MoneyInput.svelte";
	import Icon from "../ui/Icon.svelte";
	import QrCode from "../ui/QrCode.svelte";

	interface Props {
		invoice: Row | null;
		onClose: () => void;
	}

	const { invoice, onClose }: Props = $props();
	type Method = "VA" | "QRIS" | "WALLET";
	let step = $state<"amount" | "method" | "pay" | "result">("amount");
	let amount = $state<number | null>(null);
	let method = $state<Method>("VA");
	let pin = $state("");
	let outcome = $state<"success" | "pending" | "expired" | "failed">("success");
	let result = $state<{ ok: boolean; title: string; text: string; receipt?: string } | null>(null);
	let checking = $state(false);
	const remaining = $derived(invoice ? Number(invoice.total_minor) - Number(invoice.paid_minor) : 0);
	const wallet = $derived(invoice ? walletOf(String(invoice.student_id)) : undefined);

	$effect(() => {
		if (!invoice) return;
		step = "amount";
		amount = remaining;
		method = "VA";
		pin = "";
		result = null;
		outcome = "success";
	});

	async function record(channel: Method) {
		if (!invoice) return false;
		const res = await perform(() => {
			const value = amount ?? 0;
			db.insert("mod_invoice_payments", { invoice_id: invoice.id, amount_minor: value, channel, reference: channel === "VA" ? "8808120345678901" : channel === "QRIS" ? `QR${Date.now()}` : "Dompet anak", idempotency_key: db.newId(), paid_by_user_id: db.persona.guardianUserId, paid_at: new Date().toISOString() });
			const paid = Number(invoice.paid_minor) + value;
			db.update("mod_invoices", invoice.id, { paid_minor: paid, status: paid >= Number(invoice.total_minor) ? "PAID" : "PARTIAL", channel });
			if (channel === "WALLET" && wallet) {
				db.update("mod_wallets", wallet.id, { balance_minor: Number(wallet.balance_minor) - value });
				db.insert("mod_wallet_transactions", { wallet_id: wallet.id, tx_type: "DEBIT", amount_minor: value, reference: `Bayar ${String(invoice.invoice_number)}` });
			}
			return paid;
		});
		return res.ok;
	}

	async function confirm() {
		checking = true;
		await new Promise((r) => setTimeout(r, 600));
		checking = false;
		if (method === "WALLET") {
			if (!/^\d{6}$/.test(pin)) return (result = { ok: false, title: "PIN tidak valid", text: "Masukkan 6 digit PIN dompet anak." });
			if (pin === "000000") return (result = { ok: false, title: "PIN salah", text: "PIN salah (INVALID_PIN). Sisa 2 percobaan sebelum dompet terkunci." });
			if (!wallet || wallet.status === "FROZEN") return (result = { ok: false, title: "Dompet tidak dapat dipakai", text: "Dompet anak dibekukan (WALLET_FROZEN)." });
			if (Number(wallet.balance_minor) < (amount ?? 0)) return (result = { ok: false, title: "Saldo tidak cukup", text: `Saldo ${rupiah(wallet.balance_minor)}; isi saldo dulu atau pilih metode lain (INSUFFICIENT_BALANCE).` });
			const ok = await record("WALLET");
			result = ok ? { ok: true, title: "Pembayaran berhasil", text: `${rupiah(amount)} didebit dari dompet anak.`, receipt: `KW/2026/${String(db.count("mod_invoice_payments")).padStart(5, "0")}` } : null;
			step = "result";
			return;
		}
		if (outcome === "pending") return (result = { ok: false, title: "Belum ada pembayaran masuk", text: "Kami belum menerima dana. Selesaikan transfer lalu periksa lagi; status juga diperbarui otomatis." });
		if (outcome === "expired") {
			step = "result";
			return (result = { ok: false, title: "Kode bayar kedaluwarsa", text: "Batas waktu 24 jam terlewati. Buat kode bayar baru." });
		}
		if (outcome === "failed") {
			step = "result";
			return (result = { ok: false, title: "Pembayaran gagal", text: "Bank menolak transaksi (PAYMENT_DECLINED). Dana tidak terpotong; coba metode lain." });
		}
		const ok = await record(method);
		step = "result";
		result = ok ? { ok: true, title: "Pembayaran diterima", text: `${rupiah(amount)} via ${method === "VA" ? "virtual account" : "QRIS"}.`, receipt: `KW/2026/${String(db.count("mod_invoice_payments")).padStart(5, "0")}` } : null;
	}
</script>

<Dialog open={!!invoice} title={invoice ? `Bayar ${String(invoice.title)}` : ""} description={invoice ? `${String(invoice.invoice_number)} · sisa ${rupiah(remaining)}` : ""} size="md" {onClose}>
	{#if step === "amount"}
		<div class="space-y-3">
			<div class="flex gap-2"><button type="button" class="min-h-11 flex-1 rounded-md border text-sm {amount === remaining ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}" onclick={() => (amount = remaining)}>Lunasi {rupiah(remaining)}</button><button type="button" class="min-h-11 flex-1 rounded-md border text-sm {amount !== remaining ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}" onclick={() => (amount = Math.round(remaining / 2 / 100_000) * 100_000)}>Bayar sebagian</button></div>
			<MoneyInput id="pay-amount" value={amount} onChange={(v) => (amount = v)} />
			{#if amount && amount > remaining}<p class="text-sm text-rose-700">Melebihi sisa tagihan.</p>{:else if amount !== null && amount < 10_000_00}<p class="text-sm text-rose-700">Minimal Rp 10.000.</p>{/if}
		</div>
	{:else if step === "method"}
		<fieldset class="space-y-2"><legend class="sr-only">Metode bayar</legend>
			{#each [["VA", "Virtual account BSI", "landmark", "Transfer dari ATM/m-banking apa pun"], ["QRIS", "QRIS", "qr", "Pindai dengan aplikasi bank/e-wallet"], ["WALLET", "Dompet anak", "wallet", `Saldo ${rupiah(wallet?.balance_minor)}`]] as [v, l, icon, sub]}
				<label class="flex min-h-14 cursor-pointer items-center gap-3 rounded-lg border px-3 {method === v ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}"><input type="radio" name="pm" class="accent-teal-700" checked={method === v} onchange={() => (method = v as Method)} /><Icon name={icon === "landmark" ? "building" : icon} size={18} /><span><span class="block text-sm font-medium">{l}</span><span class="text-xs text-slate-500">{sub}</span></span></label>
			{/each}
		</fieldset>
	{:else if step === "pay"}
		{#if method === "VA"}
			<div class="text-center"><p class="text-sm text-slate-600">Transfer tepat</p><p class="text-2xl font-semibold">{rupiah(amount)}</p><p class="mt-3 text-sm text-slate-600">ke nomor virtual account BSI</p><p class="font-mono text-2xl font-semibold tracking-wider">8808 1203 4567 8901</p><p class="mt-1 text-xs text-slate-500">Berlaku sampai {dateTimeId(new Date(Date.now() + 86_400_000).toISOString())}</p></div>
		{:else if method === "QRIS"}
			<div class="flex flex-col items-center"><QrCode value="QRIS:{invoice?.id}:{amount}" size={180} label="QRIS pembayaran" /><p class="mt-2 text-sm">{rupiah(amount)}</p></div>
		{:else}
			<label class="block text-sm"><span class="mb-1 block font-medium">PIN dompet anak (6 digit)</span><input type="password" inputmode="numeric" maxlength="6" bind:value={pin} class="min-h-12 w-full rounded-md border border-slate-300 px-3 text-center text-xl tracking-[0.5em]" autocomplete="off" /></label>
			<p class="mt-2 text-xs text-slate-500">Demo: PIN apa pun 6 digit berhasil; 000000 = PIN salah.</p>
		{/if}
		{#if method !== "WALLET"}
			<fieldset class="mt-4 rounded-md bg-slate-50 p-3"><legend class="px-1 text-xs font-semibold text-slate-500 uppercase">Simulasikan hasil</legend><div class="flex flex-wrap gap-1">{#each [["success", "Berhasil"], ["pending", "Belum dibayar"], ["expired", "Kedaluwarsa"], ["failed", "Gagal"]] as [v, l]}<label class="rounded-full px-2.5 py-1 text-xs ring-1 ring-inset {outcome === v ? 'bg-teal-700 text-white ring-teal-700' : 'bg-white ring-slate-300'}"><input type="radio" class="sr-only" checked={outcome === v} onchange={() => (outcome = v as "success")} />{l}</label>{/each}</div></fieldset>
		{/if}
		{#if result && !result.ok}<div class="mt-3"><Banner tone="warning" title={result.title}>{result.text}</Banner></div>{/if}
	{:else if result}
		<div class="flex flex-col items-center gap-2 text-center">
			<span class="grid size-14 place-items-center rounded-full {result.ok ? 'bg-emerald-50 text-emerald-700' : 'bg-rose-50 text-rose-700'}"><Icon name={result.ok ? "check-circle" : "x-circle"} size={30} /></span>
			<p class="text-lg font-semibold">{result.title}</p>
			<p class="text-sm text-slate-600">{result.text}</p>
			{#if result.receipt}<p class="text-xs text-slate-500">Kuitansi {result.receipt} · dikirim ke e-mail Anda</p>{/if}
		</div>
	{/if}
	{#snippet footer()}
		{#if step === "amount"}<Button onclick={onClose}>Batal</Button><Button variant="primary" reason={!amount || amount < 10_000_00 || amount > remaining ? "Periksa nominal." : null} onclick={() => (step = "method")}>Lanjut</Button>
		{:else if step === "method"}<Button onclick={() => (step = "amount")}>Kembali</Button><Button variant="primary" onclick={() => { step = "pay"; result = null; }}>Lanjut</Button>
		{:else if step === "pay"}<Button onclick={() => (step = "method")}>Ganti metode</Button><Button variant="primary" loading={checking} onclick={confirm}>{method === "WALLET" ? "Bayar" : "Saya sudah membayar"}</Button>
		{:else}{#if result?.ok}<Button icon="download" onclick={() => window.print()}>Unduh kuitansi</Button>{:else}<Button onclick={() => { step = "method"; result = null; }}>Coba lagi</Button>{/if}<Button variant="primary" onclick={onClose}>Selesai</Button>{/if}
	{/snippet}
</Dialog>
