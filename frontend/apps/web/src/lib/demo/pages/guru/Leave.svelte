<script lang="ts">
	// Cuti saya: saldo, ajukan (cek bentrok jadwal & saldo), batalkan selama menunggu.
	import { daysBetween, dateId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { LEAVE_TYPES } from "../../data/faker";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	const me = db.persona.teacherEmployeeId;
	let open = $state(false);
	let form = $state({ type: LEAVE_TYPES[0] as string, start: "2026-12-21", end: "2026-12-22", reason: "" });
	let errors = $state<Record<string, string>>({});
	const query = createQuery(() => db.where("mod_leave_requests", (r) => r.employee_id === me).sort((a, b) => String(b.start_date).localeCompare(String(a.start_date))));
	const balances = $derived(db.where("mod_time_off_balances", (b) => b.employee_id === me));
	const days = $derived(Math.max(0, daysBetween(form.start, form.end) + 1));
	const balance = $derived(balances.find((b) => b.leave_type === form.type));

	async function submit() {
		const e: Record<string, string> = {};
		if (!form.start || !form.end) e.dates = "Tanggal wajib diisi.";
		else if (form.end < form.start) e.dates = "Tanggal selesai harus setelah tanggal mulai.";
		if (!form.reason.trim()) e.reason = "Alasan wajib diisi.";
		if (balance && days > Number(balance.quota_days) - Number(balance.used_days)) e.dates = `Saldo ${form.type} tersisa ${Number(balance.quota_days) - Number(balance.used_days)} hari (LEAVE_BALANCE_EXCEEDED).`;
		if (db.first("mod_leave_requests", (r) => r.employee_id === me && r.status !== "REJECTED" && String(r.start_date) <= form.end && String(r.end_date) >= form.start)) e.dates = "Bentrok dengan pengajuan lain pada tanggal tersebut (LEAVE_OVERLAP).";
		errors = e;
		if (Object.keys(e).length) return;
		const res = await perform(() => db.insert("mod_leave_requests", { employee_id: me, leave_type: form.type, start_date: form.start, end_date: form.end, reason: form.reason, status: "PENDING" }), { success: "Pengajuan terkirim ke kepala sekolah; jadwal mengajar Anda akan dicarikan guru pengganti." });
		if (res.ok) {
			open = false;
			form = { ...form, reason: "" };
		}
	}
</script>

<PageHeader title="Cuti & izin" description="Pengajuan melalui persetujuan kepala sekolah; jam mengajar diganti otomatis bila disetujui." icon="calendar-off" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Cuti & izin" }]}>
	{#snippet actions()}<Button variant="primary" icon="plus" onclick={() => (open = true)}>Ajukan cuti</Button>{/snippet}
</PageHeader>

<div class="mb-4 grid gap-3 sm:grid-cols-2">
	{#each balances as b (b.id)}<section class="rounded-lg border border-slate-200 bg-white p-4"><p class="text-sm font-medium">{b.leave_type} {b.period}</p><div class="mt-2"><Progress value={Number(b.used_days)} max={Number(b.quota_days)} label="Terpakai {b.used_days} dari {b.quota_days} hari" tone={Number(b.used_days) / Number(b.quota_days) > 0.8 ? "warning" : "accent"} /></div></section>{/each}
</div>

<QueryView {query} skeleton="list" emptyTitle="Belum ada pengajuan" emptyDescription="Pengajuan cuti Anda akan tampil di sini beserta statusnya.">
	{#snippet children(rows)}
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each rows as r (r.id)}
				<li class="flex flex-wrap items-center gap-3 px-4 py-3 text-sm">
					<span class="min-w-0 flex-1"><span class="block font-medium">{r.leave_type}</span><span class="text-xs text-slate-500">{dateId(r.start_date)} – {dateId(r.end_date)} · {r.reason}</span></span>
					<StatusBadge value={r.status} />
					{#if r.status === "PENDING"}<Button size="sm" variant="ghost" onclick={() => perform(() => db.update("mod_leave_requests", r.id, { status: "REJECTED", reason: `${String(r.reason)} (dibatalkan pemohon)` }), { success: "Pengajuan dibatalkan." })}>Batalkan</Button>{/if}
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>

<Dialog open={open} title="Ajukan cuti" onClose={() => (open = false)}>
	<div class="grid gap-3 sm:grid-cols-2">
		<label class="text-sm sm:col-span-2"><span class="mb-1 block font-medium">Jenis</span><select bind:value={form.type} class="min-h-11 w-full rounded-md border border-slate-300 px-3">{#each LEAVE_TYPES as t}<option>{t}</option>{/each}</select></label>
		<label class="text-sm"><span class="mb-1 block font-medium">Mulai</span><input type="date" bind:value={form.start} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
		<label class="text-sm"><span class="mb-1 block font-medium">Selesai</span><input type="date" bind:value={form.end} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
		{#if errors.dates}<p class="text-sm text-rose-700 sm:col-span-2" role="alert">{errors.dates}</p>{/if}
		<label class="text-sm sm:col-span-2"><span class="mb-1 block font-medium">Alasan</span><textarea bind:value={form.reason} rows="3" class="w-full rounded-md border px-3 py-2 {errors.reason ? 'border-rose-400' : 'border-slate-300'}"></textarea>{#if errors.reason}<span class="text-xs text-rose-700">{errors.reason}</span>{/if}</label>
		<div class="sm:col-span-2"><Banner tone="info">{days} hari · saldo tersisa {balance ? Number(balance.quota_days) - Number(balance.used_days) : "—"} hari.</Banner></div>
	</div>
	{#snippet footer()}<Button onclick={() => (open = false)}>Batal</Button><Button variant="primary" icon="send" onclick={submit}>Ajukan</Button>{/snippet}
</Dialog>
