<script lang="ts">
// Closing a shift: count the drawer, see at once whether it matches, and hand the money over.
import { onMount, tick } from "svelte";
import { session } from "#lib";
import { rupiah } from "../../../../shared/core/format";
import { controlClass } from "../../../../shared/ui/form/control";
import MoneyInput from "../../../../shared/ui/form/MoneyInput.svelte";
import { Banner, Button, Dialog } from "../../../../shared/ui/index";
import type { ActionPanelProps } from "../../../../app/actions";
import { countResult, drawer, type Shift } from "../../../../app/shopShift";

const { row, onClose, onDone }: ActionPanelProps = $props();

const address = $derived(`/pos/shifts/${encodeURIComponent(String(row.id))}`);

let shift = $state<Shift | null>(null);
let counted = $state<number | null>(null);
let handsOver = $state(false);
let deposit = $state<number | null>(null);
let note = $state("");
let busy = $state(false);
let error = $state<string | null>(null);
let problems = $state<{ counted?: string; deposit?: string; note?: string }>(
	{},
);

const money = $derived(shift ? drawer(shift) : null);
const result = $derived(
	money && counted !== null ? countResult(counted, money.expected) : null,
);

// The list may be older than the last sale, so the numbers are read again.
async function load() {
	error = null;
	try {
		const body = await session.client.apiList<{ data: Shift }>(address, "");
		shift = body.data;
	} catch (e) {
		error = e instanceof Error ? e.message : "Data shift gagal dimuat.";
	}
}

function check(): typeof problems {
	if (counted === null)
		return { counted: "Isi jumlah uang di laci. Tulis 0 bila kosong." };
	if (result && !result.matches && !note.trim())
		return { note: "Hitung ulang, atau tulis sebab selisihnya di sini." };
	if (handsOver && (!deposit || deposit > counted))
		return {
			deposit: "Isi lebih dari 0 dan tidak melebihi uang yang dihitung.",
		};
	return {};
}

async function submit(event: SubmitEvent) {
	event.preventDefault();
	problems = check();
	if (Object.keys(problems).length) {
		await tick();
		document
			.querySelector<HTMLElement>("#close-shift-form [aria-invalid='true']")
			?.focus();
		return;
	}
	busy = true;
	error = null;
	try {
		await session.client.apiWrite(`${address}/close`, {
			method: "POST",
			body: JSON.stringify({
				closing_cash_minor: counted,
				deposited_minor: handsOver ? deposit : undefined,
				note: result?.matches ? undefined : note.trim(),
			}),
		});
		onDone(
			handsOver
				? "Shift ditutup dan setoran tercatat."
				: "Shift ditutup. Catat setorannya di menu Shift kasir & setoran saat uang diserahkan.",
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Shift gagal ditutup.";
		// A sale made on another device changes the expected cash.
		const message = error;
		await load();
		error = message;
	} finally {
		busy = false;
	}
}

onMount(() => void load());
</script>

<Dialog
	open
	title="Tutup shift"
	description="Hitung uang di laci, termasuk kas awal."
	{onClose}
>
	{#if error}<div class="mb-4"><Banner tone="danger">{error}</Banner></div>{/if}
	{#if money}
		<form id="close-shift-form" onsubmit={submit} novalidate class="space-y-4">
			<dl class="space-y-1.5 text-sm">
				<div class="flex justify-between gap-3"><dt class="text-slate-600">Kas awal</dt><dd class="text-slate-900 tabular-nums">{rupiah(money.opening)}</dd></div>
				<div class="flex justify-between gap-3"><dt class="text-slate-600">Penjualan tunai</dt><dd class="text-slate-900 tabular-nums">{rupiah(money.cash)}</dd></div>
				<div class="flex justify-between gap-3 border-t border-slate-200 pt-1.5 font-semibold text-slate-900"><dt>Seharusnya di laci</dt><dd class="tabular-nums">{rupiah(money.expected)}</dd></div>
				{#if money.cashless !== 0}
					<div class="flex justify-between gap-3 text-slate-600"><dt>QRIS dan kartu, tidak masuk laci</dt><dd class="tabular-nums">{rupiah(money.cashless)}</dd></div>
				{/if}
			</dl>

			<div>
				<label class="mb-1 block text-sm font-medium text-slate-700" for="shift-counted">Uang yang dihitung di laci</label>
				<MoneyInput
					id="shift-counted"
					value={counted}
					onChange={(minor) => {
						// The deposit follows the count until the cashier types another amount.
						if (deposit === counted) deposit = minor;
						counted = minor;
						problems = {};
					}}
					invalid={Boolean(problems.counted)}
					describedBy="shift-counted-note"
				/>
				<p id="shift-counted-note" class="mt-1 text-sm {problems.counted ? 'text-rose-700' : result?.matches ? 'text-emerald-800' : 'text-slate-700'}" aria-live="polite">
					{problems.counted ?? result?.text ?? ""}
				</p>
			</div>

			{#if result && !result.matches}
				<div>
					<label class="mb-1 block text-sm font-medium text-slate-700" for="shift-note">Sebab selisih</label>
					<textarea id="shift-note" rows="2" maxlength="500" class={controlClass} bind:value={note} oninput={() => (problems = {})} placeholder="Contoh: salah memberi kembalian" aria-invalid={problems.note ? "true" : undefined} aria-describedby={problems.note ? "shift-note-error" : undefined}></textarea>
					{#if problems.note}<p id="shift-note-error" class="mt-1 text-sm text-rose-700">{problems.note}</p>{/if}
				</div>
			{/if}

			<div>
				<label class="flex min-h-11 cursor-pointer items-center gap-2.5 text-sm text-slate-900">
					<input
						type="checkbox"
						class="size-5 cursor-pointer accent-teal-700"
						bind:checked={handsOver}
						onchange={() => {
							deposit = handsOver ? counted : null;
							problems = {};
						}}
					/>
					Uangnya saya setorkan sekarang
				</label>
				{#if handsOver}
					<label class="mt-1 mb-1 block text-sm font-medium text-slate-700" for="shift-deposit">Uang yang disetor</label>
					<MoneyInput
						id="shift-deposit"
						value={deposit}
						onChange={(minor) => {
							deposit = minor;
							problems = {};
						}}
						invalid={Boolean(problems.deposit)}
						describedBy="shift-deposit-note"
					/>
					<p id="shift-deposit-note" class="mt-1 text-sm {problems.deposit ? 'text-rose-700' : 'text-slate-600'}">{problems.deposit ?? "Kurangi bila sebagian ditinggal di laci untuk kembalian."}</p>
				{/if}
			</div>
		</form>
	{:else if !error}
		<p class="py-6 text-center text-sm text-slate-600">Memuat catatan shift…</p>
	{/if}
	{#snippet footer()}
		<Button onclick={onClose} disabled={busy}>Batal</Button>
		{#if money}
			<Button variant="primary" loading={busy} onclick={() => (document.getElementById("close-shift-form") as HTMLFormElement | null)?.requestSubmit()}>Tutup shift</Button>
		{:else if error}
			<Button variant="primary" onclick={() => void load()}>Muat ulang</Button>
		{/if}
	{/snippet}
</Dialog>
