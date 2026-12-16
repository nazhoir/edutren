<script lang="ts">
	// Penugasan lintas lembaga: satu orang (NIK, NIY) bertugas di beberapa lembaga — tugas, nomor induk
	// lembaga, JP mengajar per lembaga, dan pengajuan tugas tambahan/mutasi ke lembaga lain.
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { UNITS, unitInfo, unitName } from "../../data/units";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let onlyMulti = $state(true);
	let term = $state("");
	let assigning = $state<Row | null>(null);
	let form = $state({ unit: "", kind: "TUGAS_TAMBAHAN", label: "", date: "2027-01-04", reason: "" });
	let formError = $state("");

	interface Person {
		personId: string;
		name: string;
		niy: string;
		rows: Row[];
		jp: number;
	}

	const query = createQuery((): Person[] => {
		if (!demo.can("HR_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin HR_READ.");
		const byPerson = new Map<string, Row[]>();
		for (const e of db.where("mod_employees", (x) => x.status === "ACTIVE" || x.status === "PENDING_SK")) byPerson.set(String(e.person_id), [...(byPerson.get(String(e.person_id)) ?? []), e]);
		return [...byPerson.entries()]
			.map(([personId, rows]) => ({ personId, rows, name: String(rows[0]?.full_name ?? ""), niy: String(db.get("core_persons", personId)?.foundation_number ?? "—"), jp: rows.reduce((n, r) => n + db.where("edu_teaching_assignments", (a) => a.employee_id === r.id && a.status === "ACTIVE").reduce((m, a) => m + Number(a.weekly_hours), 0), 0) }))
			.filter((p) => (!onlyMulti || p.rows.length > 1) && (!term.trim() || p.name.toLowerCase().includes(term.trim().toLowerCase())))
			.sort((a, b) => b.rows.length - a.rows.length || a.name.localeCompare(b.name));
	}, { isEmpty: (rows) => rows.length === 0 });

	function open(row: Row) {
		assigning = row;
		form = { unit: "", kind: "TUGAS_TAMBAHAN", label: "", date: "2027-01-04", reason: "" };
		formError = "";
	}

	async function submit() {
		const emp = assigning;
		if (!emp) return;
		if (!form.unit) return void (formError = "Pilih lembaga tujuan.");
		if (!form.label.trim()) return void (formError = "Isi tugas di lembaga tujuan.");
		const res = await perform(() => db.insert("hr_transfers", { scope_type: "INSTITUTION", scope_id: emp.scope_id, employee_id: emp.id, kind: form.kind, from_unit_id: emp.scope_id, to_unit_id: form.unit, position_label: form.label, sk_number: null, effective_on: form.date, reason: form.reason || null, status: "SUBMITTED" }), { success: "Pengajuan dikirim ke yayasan; setelah disetujui dan diterapkan, akun pegawai mendapat switch lembaga baru." });
		if (res.ok) assigning = null;
	}
</script>

<PageHeader title={view.label} description="GTK yang bertugas di lebih dari satu lembaga: satu akun, satu NIY, nomor induk & tugas berbeda per lembaga." icon="repeat" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}<Button href="/demo/admin/modules/{module.code}/mutasi">Riwayat mutasi</Button>{/snippet}
</PageHeader>

<div class="mb-3 flex flex-wrap gap-2">
	<input type="search" bind:value={term} placeholder="Cari nama" aria-label="Cari pegawai" class="min-h-11 min-w-0 flex-1 rounded-md border border-slate-300 px-3 text-sm" />
	<label class="flex min-h-11 items-center gap-2 rounded-md border border-slate-300 bg-white px-3 text-sm"><input type="checkbox" bind:checked={onlyMulti} class="size-4 accent-teal-700" />Hanya yang bertugas di &gt; 1 lembaga</label>
</div>

<QueryView {query} skeleton="list" emptyTitle="Tidak ada pegawai lintas lembaga" emptyDescription="Matikan filter untuk melihat semua pegawai.">
	{#snippet children(people)}
		<ul class="space-y-3">
			{#each people.slice(0, 40) as p (p.personId)}
				<li class="rounded-lg border border-slate-200 bg-white p-3 sm:p-4">
					<div class="flex flex-wrap items-center gap-2"><span class="min-w-0 flex-1"><span class="block truncate text-sm font-semibold">{p.name}</span><span class="block font-mono text-xs text-slate-500">NIY {p.niy} · {p.jp} JP mengajar total</span></span>{#if demo.can("HR_WRITE")}<Button size="sm" icon="plus" onclick={() => open(p.rows[0] as Row)}>Tugaskan ke lembaga lain</Button>{/if}</div>
					<ul class="mt-2 grid gap-2 sm:grid-cols-2 xl:grid-cols-3">
						{#each p.rows as r (r.id)}
							<li class="flex min-w-0 items-start gap-2 rounded-md bg-slate-50 px-3 py-2"><span class="min-w-0 flex-1"><a href="/demo/admin/modules/employees/pegawai/{r.id}" class="block truncate text-sm font-medium hover:text-teal-800">{unitName(r.scope_id)}</a><span class="block truncate text-xs text-slate-600">{r.position}</span><span class="block font-mono text-[11px] text-slate-500">{r.member_number ?? "nomor belum terbit"}</span></span><StatusBadge value={r.status} /></li>
						{/each}
					</ul>
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>

<Dialog open={!!assigning} title="Tugaskan ke lembaga lain" description={assigning ? `${String(assigning.full_name)} — saat ini di ${unitName(assigning.scope_id)}` : ""} onClose={() => (assigning = null)}>
	<div class="space-y-3">
		<label class="block text-sm"><span class="mb-1 block font-medium">Lembaga tujuan <span class="text-rose-600">*</span></span><select bind:value={form.unit} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3"><option value="">— Pilih —</option>{#each UNITS.filter((u) => !db.first("mod_employees", (e) => e.person_id === assigning?.person_id && e.scope_id === u.id && e.status === "ACTIVE")) as u (u.id)}<option value={u.id}>{u.name}</option>{/each}</select></label>
		<fieldset class="text-sm"><legend class="mb-1 font-medium">Jenis</legend><div class="grid gap-2 sm:grid-cols-2">{#each [["TUGAS_TAMBAHAN", "Tugas tambahan", "Tetap di lembaga asal + bertugas di tujuan"], ["MUTASI", "Mutasi", "Pindah penuh; tugas di lembaga asal berakhir"]] as [v, l, d] (v)}<label class="flex cursor-pointer gap-2 rounded-md border p-2 {form.kind === v ? 'border-teal-600 bg-teal-50' : 'border-slate-200'}"><input type="radio" name="mu-kind" value={v} checked={form.kind === v} onchange={() => (form.kind = v)} class="mt-1 accent-teal-700" /><span><span class="block font-medium">{l}</span><span class="block text-xs text-slate-500">{d}</span></span></label>{/each}</div></fieldset>
		<label class="block text-sm"><span class="mb-1 block font-medium">Tugas di lembaga tujuan <span class="text-rose-600">*</span></span><input bind:value={form.label} placeholder={form.unit && unitInfo(form.unit)?.category === "PESANTREN" ? "mis. Ustadz Fiqih (Wustha)" : "mis. Guru Biologi 6 JP"} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
		<div class="grid gap-3 sm:grid-cols-2"><label class="block text-sm"><span class="mb-1 block font-medium">Mulai</span><input type="date" bind:value={form.date} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label><label class="block text-sm"><span class="mb-1 block font-medium">Alasan</span><input bind:value={form.reason} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label></div>
		{#if formError}<p class="text-sm text-rose-700">{formError}</p>{/if}
	</div>
	{#snippet footer()}<Button onclick={() => (assigning = null)}>Batal</Button><Button variant="primary" icon="send" onclick={submit}>Ajukan ke yayasan</Button>{/snippet}
</Dialog>
