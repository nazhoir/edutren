<script lang="ts">
	// Dompet pemilik (siswa) atau anak (wali): saldo, batas harian, riwayat, tabungan, PIN, isi saldo, mandat.
	import { dateTimeId, rupiah } from "../core/format";
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import { perform } from "../state/query.svelte";
	import Banner from "../ui/Banner.svelte";
	import Button from "../ui/Button.svelte";
	import Dialog from "../ui/Dialog.svelte";
	import MoneyInput from "../ui/form/MoneyInput.svelte";
	import Progress from "../ui/Progress.svelte";
	import QrCode from "../ui/QrCode.svelte";
	import StatusBadge from "../ui/StatusBadge.svelte";
	import Tabs from "../ui/Tabs.svelte";

	interface Props {
		wallet: Row;
		mode: "siswa" | "wali";
	}

	const { wallet, mode }: Props = $props();
	let tab = $state("riwayat");
	let topup = $state<{ amount: number | null; method: "VA" | "QRIS"; stage: "form" | "pay" | "done" }>({ amount: 100_000_00, method: "VA", stage: "form" });
	let topupOpen = $state(false);
	let limit = $state<number | null>(null);
	let pin = $state({ old: "", next: "", confirm: "" });
	let pinError = $state("");
	const tx = $derived(db.where("mod_wallet_transactions", (t) => t.wallet_id === wallet.id).sort((a, b) => String(b.created_at).localeCompare(String(a.created_at))));
	const savings = $derived(db.where("mod_savings", (s) => s.wallet_id === wallet.id));
	const mandates = $derived(db.where("mod_wallet_mandates", (m) => m.wallet_id === wallet.id));
	const locked = $derived(Number(wallet.pin_failed_count) >= 3 || !!wallet.pin_locked_until);
	const sign = (t: Row) => (t.tx_type === "DEBIT" || t.tx_type === "TRANSFER_OUT" ? -1 : 1);

	async function finishTopup() {
		const amount = topup.amount ?? 0;
		const res = await perform(() => {
			db.insert("mod_wallet_transactions", { wallet_id: wallet.id, tx_type: "TOPUP", amount_minor: amount, reference: `Top-up wali via ${topup.method}`, actor_user_id: db.persona.guardianUserId });
			return db.update("mod_wallets", wallet.id, { balance_minor: Number(wallet.balance_minor) + amount });
		}, { success: `Saldo bertambah ${rupiah(amount)}.` });
		if (res.ok) topup = { ...topup, stage: "done" };
	}

	async function savePin() {
		pinError = "";
		if (!/^\d{6}$/.test(pin.next)) return (pinError = "PIN baru harus 6 digit angka.");
		if (pin.next !== pin.confirm) return (pinError = "Konfirmasi PIN tidak sama.");
		if (/^(\d)\1{5}$|123456|654321/.test(pin.next)) return (pinError = "PIN terlalu mudah ditebak.");
		const res = await perform(() => db.update("mod_wallets", wallet.id, { pin_failed_count: 0, pin_locked_until: null }), { success: "PIN diganti." });
		if (res.ok) pin = { old: "", next: "", confirm: "" };
	}
</script>

<div class="grid gap-4 lg:grid-cols-[22rem_1fr]">
	<section class="space-y-4">
		<div class="rounded-xl bg-teal-800 p-5 text-white">
			<p class="text-sm opacity-80">Saldo dompet</p>
			<p class="mt-1 text-3xl font-semibold tabular-nums">{rupiah(wallet.balance_minor)}</p>
			<div class="mt-3"><Progress value={Number(wallet.spent_today_minor)} max={Number(wallet.daily_limit_minor) || 1} tone="warning" label="Belanja hari ini {rupiah(wallet.spent_today_minor)} / {rupiah(wallet.daily_limit_minor)}" /></div>
			<div class="mt-3 flex items-center gap-2 text-xs"><StatusBadge value={wallet.status} />{#if locked}<span class="rounded bg-amber-300 px-1.5 text-amber-950">PIN terkunci</span>{/if}</div>
		</div>
		{#if wallet.status === "FROZEN"}<Banner tone="danger" title="Dompet dibekukan">Belanja dan isi saldo ditolak. Hubungi bendahara sekolah.</Banner>{/if}
		{#if mode === "wali"}
			<Button variant="primary" full icon="plus" reason={wallet.status === "FROZEN" ? "Dompet dibekukan." : null} onclick={() => { topup = { amount: 100_000_00, method: "VA", stage: "form" }; topupOpen = true; }}>Isi saldo</Button>
			<section class="rounded-lg border border-slate-200 bg-white p-4"><p class="text-sm font-medium">Batas belanja harian</p><div class="mt-2 flex gap-2"><div class="flex-1"><MoneyInput id="lim" value={limit ?? wallet.daily_limit_minor} onChange={(v) => (limit = v)} /></div><Button onclick={() => perform(() => db.update("mod_wallets", wallet.id, { daily_limit_minor: limit ?? wallet.daily_limit_minor }), { success: "Batas harian diperbarui." })}>Simpan</Button></div></section>
		{:else}
			<section class="flex flex-col items-center rounded-lg border border-slate-200 bg-white p-4 text-center"><QrCode value="WALLET:{wallet.id.slice(0, 8)}" size={150} label="QR bayar" /><p class="mt-2 text-xs text-slate-600">Tunjukkan QR ini di kantin/koperasi. QR berubah tiap 60 detik.</p></section>
		{/if}
	</section>
	<section>
		<Tabs tabs={[{ key: "riwayat", label: "Riwayat", count: tx.length }, { key: "tabungan", label: "Tabungan", count: savings.length }, ...(mode === "wali" ? [{ key: "mandat", label: "Auto-debit" }] : [{ key: "pin", label: "PIN" }])]} active={tab} onChange={(k) => (tab = k)} />
		{#if tab === "riwayat"}
			<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
				{#each tx.slice(0, 30) as t (t.id)}<li class="flex items-center gap-3 px-4 py-2.5 text-sm"><span class="min-w-0 flex-1"><span class="block truncate">{t.reference ?? t.tx_type}</span><span class="text-xs text-slate-500">{dateTimeId(t.created_at)}</span></span><span class="font-semibold tabular-nums {sign(t) < 0 ? 'text-rose-700' : 'text-emerald-700'}">{sign(t) < 0 ? "−" : "+"}{rupiah(t.amount_minor)}</span></li>{:else}<li class="px-4 py-8 text-center text-sm text-slate-600">Belum ada transaksi.</li>{/each}
			</ul>
		{:else if tab === "tabungan"}
			<ul class="space-y-2">{#each savings as s (s.id)}<li class="rounded-lg border border-slate-200 bg-white p-4"><div class="flex justify-between text-sm"><span class="font-medium">{s.name}</span><span class="tabular-nums">{rupiah(s.saved_minor)} / {rupiah(s.target_minor)}</span></div><div class="mt-2"><Progress value={Number(s.saved_minor)} max={Number(s.target_minor)} showValue label="Terkumpul" /></div></li>{:else}<li class="rounded-lg border border-dashed border-slate-300 p-6 text-center text-sm text-slate-600">Belum ada tabungan bertarget.</li>{/each}</ul>
		{:else if tab === "mandat"}
			<div class="space-y-2">
				{#each mandates as m (m.id)}<div class="flex flex-wrap items-center gap-3 rounded-lg border border-slate-200 bg-white p-4 text-sm"><span class="flex-1">Auto-debit tagihan sampai {rupiah(m.period_limit_minor)}/bulan{m.expires_at ? ` · berlaku s.d. ${dateTimeId(m.expires_at)}` : ""}</span><StatusBadge value={m.active ? "ACTIVE" : "INACTIVE"} label={m.active ? "Aktif" : m.revoked_at ? "Dicabut" : "Nonaktif"} />{#if m.active}<Button size="sm" variant="danger" onclick={() => perform(() => db.update("mod_wallet_mandates", m.id, { active: false, revoked_at: new Date().toISOString() }), { success: "Mandat dicabut; tagihan berikutnya tidak didebit otomatis." })}>Cabut</Button>{/if}</div>{/each}
				{#if !mandates.some((m) => m.active)}<Button icon="repeat" onclick={() => perform(() => db.insert("mod_wallet_mandates", { wallet_id: wallet.id, guardian_person_id: db.persona.guardianPersonId, period_limit_minor: 1_000_000_00, active: true, expires_at: "2027-06-30T16:59:59.000Z", revoked_at: null }), { success: "Mandat auto-debit aktif (batas Rp 1.000.000/bulan)." })}>Aktifkan auto-debit tagihan</Button>{/if}
				<Banner tone="info">Dengan mandat, tagihan SPP dibayar otomatis dari saldo dompet saat terbit bila saldo cukup; satu transaksi atomik dengan pencatatan tagihan.</Banner>
			</div>
		{:else}
			<section class="max-w-sm space-y-3 rounded-lg border border-slate-200 bg-white p-4">
				{#if locked}<Banner tone="warning">PIN terkunci setelah {wallet.pin_failed_count}× salah. Minta TU membuka kunci, lalu ganti PIN.</Banner>{/if}
				{#each [["old", "PIN lama"], ["next", "PIN baru (6 digit)"], ["confirm", "Ulangi PIN baru"]] as [k, l]}<label class="block text-sm"><span class="mb-1 block font-medium">{l}</span><input type="password" inputmode="numeric" maxlength="6" autocomplete="off" class="min-h-11 w-full rounded-md border border-slate-300 px-3 tracking-widest" value={pin[k as "old"]} oninput={(e) => (pin = { ...pin, [k]: (e.currentTarget as HTMLInputElement).value })} /></label>{/each}
				{#if pinError}<p class="text-sm text-rose-700" role="alert">{pinError}</p>{/if}
				<Button variant="primary" reason={locked ? "PIN terkunci." : null} onclick={savePin}>Ganti PIN</Button>
			</section>
		{/if}
	</section>
</div>

<Dialog open={topupOpen} title="Isi saldo dompet" size="sm" onClose={() => (topupOpen = false)}>
	{#if topup.stage === "form"}
		<div class="space-y-3">
			<div class="flex flex-wrap gap-2">{#each [50_000_00, 100_000_00, 200_000_00] as v}<button type="button" class="min-h-10 rounded-md border px-3 text-sm {topup.amount === v ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}" onclick={() => (topup = { ...topup, amount: v })}>{rupiah(v)}</button>{/each}</div>
			<MoneyInput id="tp" value={topup.amount} onChange={(v) => (topup = { ...topup, amount: v })} />
			<fieldset class="flex gap-2"><legend class="sr-only">Metode</legend>{#each ["VA", "QRIS"] as m}<label class="flex min-h-11 flex-1 items-center justify-center gap-2 rounded-md border text-sm {topup.method === m ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}"><input type="radio" class="sr-only" checked={topup.method === m} onchange={() => (topup = { ...topup, method: m as "VA" })} />{m === "VA" ? "Virtual account" : "QRIS"}</label>{/each}</fieldset>
		</div>
	{:else if topup.stage === "pay"}
		{#if topup.method === "VA"}<div class="text-center"><p class="text-sm text-slate-600">Transfer tepat {rupiah(topup.amount)} ke VA BSI:</p><p class="mt-2 font-mono text-2xl font-semibold tracking-wider">8808 1203 4567 8901</p><p class="mt-1 text-xs text-slate-500">Berlaku 24 jam · otomatis terverifikasi</p></div>{:else}<div class="flex flex-col items-center"><QrCode value="QRIS:{topup.amount}" size={170} label="QRIS isi saldo" /><p class="mt-2 text-xs text-slate-500">Pindai dengan aplikasi bank/e-wallet</p></div>{/if}
	{:else}
		<Banner tone="success" title="Isi saldo berhasil">Saldo kini {rupiah(db.get("mod_wallets", wallet.id)?.balance_minor)}.</Banner>
	{/if}
	{#snippet footer()}
		{#if topup.stage === "form"}<Button onclick={() => (topupOpen = false)}>Batal</Button><Button variant="primary" reason={!topup.amount || topup.amount < 10_000_00 ? "Minimal Rp 10.000." : null} onclick={() => (topup = { ...topup, stage: "pay" })}>Lanjut bayar</Button>
		{:else if topup.stage === "pay"}<Button onclick={() => (topup = { ...topup, stage: "form" })}>Ubah</Button><Button variant="primary" onclick={finishTopup}>Saya sudah membayar</Button>
		{:else}<Button variant="primary" onclick={() => (topupOpen = false)}>Selesai</Button>{/if}
	{/snippet}
</Dialog>
