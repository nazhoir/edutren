<script lang="ts">
	// Wizard tagihan massal: sasaran → rincian → pratinjau → terbitkan (per baris, hasil dilaporkan).
	import { rupiah } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { titleOf } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import MoneyInput from "../../ui/form/MoneyInput.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let step = $state(1);
	let target = $state<"group" | "level" | "all">("group");
	let groupId = $state("");
	let level = $state("X");
	let title = $state("SPP Januari 2027");
	let amount = $state<number | null>(750_000_00);
	let dueOn = $state("2027-01-10");
	let skipExisting = $state(true);
	let busy = $state(false);
	let result = $state<{ created: number; skipped: { name: string; reason: string }[] } | null>(null);

	const query = createQuery(() => {
		if (!demo.can("FINANCE_WRITE")) throw new ApiError(403, "PERMISSION_DENIED", "Tagihan massal memerlukan izin FINANCE_WRITE.");
		return scoped("edu_study_groups", (g) => g.group_type === "PRIMARY_HOMEROOM");
	});

	const recipients = $derived.by((): Row[] => {
		const active = scoped("mod_students", (s) => s.status === "ACTIVE");
		if (target === "all") return active;
		if (target === "level") return active.filter((s) => String(s.grade).startsWith(level) && !(level === "X" && String(s.grade).startsWith("XI")) && !(level === "XI" && String(s.grade).startsWith("XII")));
		return active.filter((s) => s.study_group_id === groupId);
	});
	const existing = $derived(new Set(db.where("mod_invoices", (i) => i.title === title && i.status !== "VOID").map((i) => String(i.student_id))));
	const errors = $derived({
		title: title.trim() ? "" : "Jenis tagihan wajib diisi.",
		amount: amount && amount > 0 ? "" : "Nominal harus lebih dari Rp 0.",
		due: dueOn ? "" : "Jatuh tempo wajib diisi.",
		target: recipients.length ? "" : "Tidak ada peserta didik aktif pada sasaran ini.",
	});
	const valid = $derived(!Object.values(errors).some(Boolean));

	async function publish() {
		busy = true;
		const res = await perform(() => {
			const skipped: { name: string; reason: string }[] = [];
			let created = 0;
			for (const s of recipients) {
				if (skipExisting && existing.has(s.id)) {
					skipped.push({ name: String(s.full_name), reason: "Sudah punya tagihan dengan jenis yang sama." });
					continue;
				}
				db.insert("mod_invoices", { invoice_number: `INV/2027/${String(db.count("mod_invoices") + 1).padStart(5, "0")}`, student_id: s.id, total_minor: amount, paid_minor: 0, status: "UNPAID", channel: null, title, due_on: dueOn });
				created++;
			}
			return { created, skipped };
		}, { success: (r) => `${r.created} tagihan diterbitkan.` });
		busy = false;
		if (res.ok) {
			result = res.value;
			step = 4;
		}
	}
</script>

<PageHeader title={view.label} description="Terbitkan tagihan sekaligus untuk satu rombel, satu tingkat, atau seluruh peserta didik aktif." icon="layers" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]} />

<QueryView {query} skeleton="form">
	{#snippet children(groups)}
		<ol class="mb-5 grid grid-cols-4 gap-2 text-xs" aria-label="Langkah">
			{#each ["Sasaran", "Rincian", "Pratinjau", "Hasil"] as label, i}
				<li class="rounded-md px-2 py-2 text-center {step === i + 1 ? 'bg-teal-700 font-semibold text-white' : step > i + 1 ? 'bg-teal-50 text-teal-900' : 'bg-white text-slate-500 ring-1 ring-slate-200'}" aria-current={step === i + 1 ? "step" : undefined}>{i + 1}. {label}</li>
			{/each}
		</ol>

		{#if step === 1}
			<section class="rounded-lg border border-slate-200 bg-white p-5">
				<fieldset class="space-y-3">
					<legend class="text-sm font-semibold text-slate-900">Siapa yang ditagih?</legend>
					{#each [["group", "Satu rombel"], ["level", "Satu tingkat"], ["all", "Semua peserta didik aktif"]] as [value, label]}
						<label class="flex min-h-11 items-center gap-3 rounded-md border px-3 text-sm {target === value ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}"><input type="radio" name="target" checked={target === value} onchange={() => (target = value as "group")} class="accent-teal-700" />{label}</label>
					{/each}
				</fieldset>
				{#if target === "group"}
					<label class="mt-4 block text-sm font-medium" for="bb-group">Rombel</label>
					<select id="bb-group" bind:value={groupId} class="mt-1 min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm">
						<option value="">— Pilih rombel —</option>
						{#each groups as g (g.id)}<option value={g.id}>{titleOf("edu_study_groups", g)}</option>{/each}
					</select>
				{:else if target === "level"}
					<label class="mt-4 block text-sm font-medium" for="bb-level">Tingkat</label>
					<select id="bb-level" bind:value={level} class="mt-1 min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm"><option>X</option><option>XI</option><option>XII</option></select>
				{/if}
				<p class="mt-3 text-sm text-slate-600">{recipients.length} peserta didik aktif akan ditagih.</p>
				{#if errors.target && (target !== "group" || groupId)}<p class="mt-1 text-sm text-rose-700" role="alert">{errors.target}</p>{/if}
				<div class="mt-5 flex justify-end"><Button variant="primary" iconRight="arrow-right" reason={errors.target ? "Pilih sasaran yang memiliki peserta didik aktif." : null} onclick={() => (step = 2)}>Lanjut</Button></div>
			</section>
		{:else if step === 2}
			<section class="grid gap-4 rounded-lg border border-slate-200 bg-white p-5 sm:grid-cols-2">
				<div class="sm:col-span-2"><label class="text-sm font-medium" for="bb-title">Jenis tagihan *</label><input id="bb-title" bind:value={title} class="mt-1 min-h-11 w-full rounded-md border px-3 text-sm {errors.title ? 'border-rose-400' : 'border-slate-300'}" />{#if errors.title}<p class="mt-1 text-xs text-rose-700">{errors.title}</p>{/if}</div>
				<div><label class="text-sm font-medium" for="bb-amount">Nominal per peserta *</label><div class="mt-1"><MoneyInput id="bb-amount" value={amount} onChange={(v) => (amount = v)} invalid={!!errors.amount} /></div>{#if errors.amount}<p class="mt-1 text-xs text-rose-700">{errors.amount}</p>{/if}</div>
				<div><label class="text-sm font-medium" for="bb-due">Jatuh tempo *</label><input id="bb-due" type="date" bind:value={dueOn} class="mt-1 min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" /></div>
				<label class="flex items-center gap-2 text-sm sm:col-span-2"><input type="checkbox" bind:checked={skipExisting} class="size-4 accent-teal-700" />Lewati peserta yang sudah punya tagihan jenis yang sama (cegah ganda)</label>
				<div class="flex justify-between sm:col-span-2"><Button icon="arrow-left" onclick={() => (step = 1)}>Kembali</Button><Button variant="primary" iconRight="arrow-right" reason={valid ? null : "Lengkapi rincian tagihan."} onclick={() => (step = 3)}>Pratinjau</Button></div>
			</section>
		{:else if step === 3}
			<section class="rounded-lg border border-slate-200 bg-white p-5">
				<div class="grid gap-3 sm:grid-cols-3">
					<div class="rounded-md bg-slate-50 p-3"><p class="text-xs text-slate-500">Penerima</p><p class="text-xl font-semibold">{recipients.length}</p></div>
					<div class="rounded-md bg-slate-50 p-3"><p class="text-xs text-slate-500">Dilewati (sudah ada)</p><p class="text-xl font-semibold">{skipExisting ? recipients.filter((s) => existing.has(s.id)).length : 0}</p></div>
					<div class="rounded-md bg-teal-50 p-3"><p class="text-xs text-teal-800">Total diterbitkan</p><p class="text-xl font-semibold text-teal-900">{rupiah((amount ?? 0) * (recipients.length - (skipExisting ? recipients.filter((s) => existing.has(s.id)).length : 0)))}</p></div>
				</div>
				<div class="mt-4 max-h-72 overflow-auto rounded-md border border-slate-200">
					<table class="w-full text-sm"><thead class="sticky top-0 bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Peserta didik</th><th class="px-3 py-2">Rombel</th><th class="px-3 py-2 text-right">Nominal</th><th class="px-3 py-2">Keterangan</th></tr></thead>
						<tbody>{#each recipients as s (s.id)}<tr class="border-t border-slate-100"><td class="px-3 py-2">{s.full_name}</td><td class="px-3 py-2">{s.grade}</td><td class="px-3 py-2 text-right tabular-nums">{rupiah(amount)}</td><td class="px-3 py-2 text-xs {skipExisting && existing.has(s.id) ? 'text-amber-700' : 'text-slate-500'}">{skipExisting && existing.has(s.id) ? "Dilewati: sudah ada" : "Baru"}</td></tr>{/each}</tbody>
					</table>
				</div>
				<div class="mt-4"><Banner tone="info">Tagihan diterbitkan berstatus Belum bayar; wali mendapat notifikasi dan dapat membayar via VA/QRIS/dompet.</Banner></div>
				<div class="mt-5 flex justify-between"><Button icon="arrow-left" onclick={() => (step = 2)}>Kembali</Button><Button variant="primary" icon="check" loading={busy} onclick={publish}>Terbitkan tagihan</Button></div>
			</section>
		{:else if result}
			<section class="space-y-4 rounded-lg border border-slate-200 bg-white p-5">
				<Banner tone={result.skipped.length ? "warning" : "success"} title="{result.created} tagihan diterbitkan">{result.skipped.length} dilewati.</Banner>
				{#if result.skipped.length}<ul class="list-inside list-disc text-sm text-slate-700">{#each result.skipped.slice(0, 10) as s}<li>{s.name} — {s.reason}</li>{/each}</ul>{/if}
				<div class="flex gap-2"><Button href="/demo/admin/modules/invoicing/tagihan" variant="primary">Lihat daftar tagihan</Button><Button onclick={() => { step = 1; result = null; }}>Buat lagi</Button></div>
			</section>
		{/if}
	{/snippet}
</QueryView>
