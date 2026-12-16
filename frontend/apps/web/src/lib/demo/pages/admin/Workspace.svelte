<script lang="ts">
	// Profil yayasan + unit lembaga. Aturan bentuk ruang kerja: satu Yayasan ATAU satu lembaga mandiri;
	// Yayasan boleh menambah banyak lembaga (keputusan pemilik 2026-12-11).
	import { getTerminology } from "@edutren/i18n-terms";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { UNIT_IDENTIFIERS, UNITS, diniyahTypeLabel, requiresPesantren, unitIdentifiers, unitInfo, type UnitIdentifierKey } from "../../data/units";
	import { actionsFor, type RowAction } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import FieldInput from "../../ui/form/FieldInput.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	let adding = $state(false);
	let form = $state<Record<string, unknown>>({ category: "FORMAL", governance_mode: "MANAGED", calendar: "MASEHI" });
	let errors = $state<Record<string, string>>({});
	let action = $state<RowAction | null>(null);
	let target = $state<Row[]>([]);
	const query = createQuery(() => db.all("core_units"));
	const CATEGORY = [{ value: "FORMAL", label: "Sekolah formal" }, { value: "PESANTREN", label: "Pesantren" }, { value: "DINIYAH", label: "Pendidikan diniyah (PDF / MDT / SPM)" }, { value: "NON_FORMAL", label: "Kursus / non-formal" }, { value: "HIGHER_ED", label: "Perguruan tinggi" }];
	const CALENDAR = [{ value: "MASEHI", label: "Masehi" }, { value: "HIJRI", label: "Hijriah" }];
	const DINIYAH_TYPES = [{ value: "PDF", label: "PDF — Pendidikan Diniyah Formal" }, { value: "MDT", label: "MDT — Madrasah Diniyah Takmiliyah" }, { value: "SPM", label: "SPM — Satuan Pendidikan Mu'adalah" }];
	const PESANTREN_UNITS = [{ value: "", label: "Tidak di pesantren (khusus MDT)" }, ...UNITS.filter((u) => u.category === "PESANTREN").map((u) => ({ value: u.id, label: u.name }))];

	function pickCategory(value: unknown) {
		const category = String(value);
		form = { ...form, category, calendar: category === "PESANTREN" || category === "DINIYAH" ? "HIJRI" : "MASEHI", ...(category === "DINIYAH" ? { diniyah_type: form.diniyah_type ?? "MDT" } : { diniyah_type: null, parent_unit_id: null }) };
	}

	async function save() {
		const e: Record<string, string> = {};
		if (!String(form.name ?? "").trim()) e.name = "Nama lembaga wajib diisi.";
		if (form.category === "DINIYAH") {
			if (!form.diniyah_type) e.diniyah_type = "Jenis pendidikan diniyah wajib dipilih.";
			if (requiresPesantren(form.diniyah_type) && unitInfo(String(form.parent_unit_id ?? ""))?.category !== "PESANTREN") e.parent_unit_id = "PDF dan SPM wajib berada di bawah pondok pesantren.";
		}
		for (const key of Object.keys(UNIT_IDENTIFIERS) as UnitIdentifierKey[]) {
			const value = String(form[key] ?? "").trim();
			if (value && !/^[A-Z0-9]{6,20}$/.test(value)) e[key] = `${UNIT_IDENTIFIERS[key]} 6–20 karakter huruf besar/angka.`;
		}
		errors = e;
		if (Object.keys(e).length) return;
		const payload: Record<string, unknown> = { ...form, diniyah_type: form.category === "DINIYAH" ? form.diniyah_type : null, parent_unit_id: form.category === "DINIYAH" ? String(form.parent_unit_id ?? "") || null : null };
		for (const key of Object.keys(UNIT_IDENTIFIERS)) payload[key] = String(payload[key] ?? "").trim() || null;
		const res = await perform(() => db.insert("core_units", { ...payload, status: "ACTIVE", level_label: CATEGORY.find((c) => c.value === form.category)?.label }), { success: "Lembaga ditambahkan ke yayasan." });
		if (res.ok) {
			adding = false;
			form = { category: "FORMAL", governance_mode: "MANAGED", calendar: "MASEHI" };
		}
	}
</script>

<PageHeader title="Profil ruang kerja & unit" description="Yayasan Pendidikan Al-Hikmah · mode yayasan dengan lembaga di bawahnya." icon="building" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: "Ruang kerja" }]}>
	{#snippet actions()}{#if demo.can("MANAGE")}<Button variant="primary" icon="plus" onclick={() => (adding = true)}>Tambah lembaga</Button>{/if}{/snippet}
</PageHeader>

<div class="mb-4 grid gap-4 lg:grid-cols-3">
	<section class="rounded-lg border border-slate-200 bg-white p-4 lg:col-span-2">
		<h2 class="text-sm font-semibold">Yayasan</h2>
		<dl class="mt-3 grid gap-3 text-sm sm:grid-cols-2">
			<div><dt class="text-xs text-slate-500">Nama</dt><dd class="font-medium">Yayasan Pendidikan Al-Hikmah</dd></div>
			<div><dt class="text-xs text-slate-500">Akta / SK Kemenkumham</dt><dd>AHU-0012345.AH.01.04.Tahun 2015</dd></div>
			<div><dt class="text-xs text-slate-500">Token lisensi Edutren</dt><dd class="font-mono text-xs">PSTR-••••-••••-7F2A <span class="ml-1 rounded bg-emerald-50 px-1.5 text-emerald-800">terverifikasi</span></dd></div>
			<div><dt class="text-xs text-slate-500">Token integrasi lembaga</dt><dd class="font-mono text-xs">pyr_alhikmah.or.id|•••••• <button type="button" class="ml-1 text-teal-800 hover:underline" onclick={() => demo.toast("Token integrasi dirotasi", "info", "Token lama langsung tidak berlaku.")}>Rotasi</button></dd></div>
		</dl>
	</section>
	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<h2 class="text-sm font-semibold">Aturan bentuk ruang kerja</h2>
		<ul class="mt-2 space-y-1.5 text-sm text-slate-700">
			<li class="flex gap-2"><Icon name="check" size={16} class="mt-0.5 text-emerald-600" />Satu instans berisi satu Yayasan <em>atau</em> satu lembaga mandiri.</li>
			<li class="flex gap-2"><Icon name="check" size={16} class="mt-0.5 text-emerald-600" />Yayasan boleh menambah lembaga tanpa batas.</li>
			<li class="flex gap-2"><Icon name="x" size={16} class="mt-0.5 text-rose-600" />Tidak dapat membuat Yayasan kedua.</li>
		</ul>
	</section>
</div>

<QueryView {query} skeleton="cards" emptyTitle="Belum ada lembaga" emptyDescription="Tambahkan lembaga pertama di bawah yayasan ini.">
	{#snippet children(units)}
		<ul class="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
			{#each units as u (u.id)}
				{@const terms = getTerminology(String(u.category))}
				{@const diniyah = diniyahTypeLabel(u.diniyah_type)}
				{@const parent = u.parent_unit_id ? unitInfo(String(u.parent_unit_id)) : undefined}
				{@const acts = actionsFor("core_units").filter((a) => a.from?.includes(String(u.status)) && demo.can(a.permission))}
				<li class="rounded-lg border border-slate-200 bg-white p-4">
					<div class="flex items-start justify-between gap-2"><div><p class="font-semibold">{u.name}</p><p class="text-xs text-slate-500">{u.level_label}{diniyah ? ` · ${diniyah}` : ""} · {unitIdentifiers(u)} · {u.calendar === "HIJRI" ? "Hijriah" : "Masehi"}</p>{#if parent}<p class="text-xs text-slate-500">Berada di {parent.name}</p>{/if}</div><StatusBadge value={u.status} /></div>
					<p class="mt-2 text-xs text-slate-600">{u.address}</p>
					<p class="mt-2 text-xs text-slate-600">Istilah: {terms.student} · {terms.teacher} · {terms.group} · {terms.period}</p>
					<p class="mt-1 text-xs text-slate-500">Tata kelola: {u.governance_mode === "MANAGED" ? "dikelola yayasan" : u.governance_mode === "AFFILIATED" ? "afiliasi (instans terpisah, terverifikasi token)" : "mandiri"}</p>
					<p class="mt-2 text-sm text-slate-700"><b class="tabular-nums">{db.count("mod_students", (s) => s.scope_id === u.id && s.status === "ACTIVE")}</b> {terms.student.toLowerCase()} aktif · <b class="tabular-nums">{db.count("mod_employees", (e) => e.scope_id === u.id && e.status === "ACTIVE")}</b> pegawai · <b class="tabular-nums">{db.count("core_context_memberships", (m) => m.unit_id === u.id && m.is_active === true)}</b> penugasan akun</p>
					<div class="mt-3 flex flex-wrap gap-2">{#if u.status === "ACTIVE"}<Button size="sm" variant="primary" icon="arrow-right" href="/demo/admin?lembaga={u.id}">Kelola lembaga ini</Button>{/if}{#each acts as a (a.key)}<Button size="sm" variant={a.tone === "danger" ? "danger" : "secondary"} onclick={() => { target = [u]; action = a; }}>{a.label}</Button>{/each}</div>
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>

<ActionDialog table="core_units" rows={target} {action} onClose={() => (action = null)} />
<Dialog open={adding} title="Tambah lembaga" description="Lembaga baru langsung berada di bawah yayasan; tidak perlu token." onClose={() => (adding = false)}>
	<div class="grid gap-4 sm:grid-cols-2">
		<FieldInput field={{ name: "name", label: "Nama lembaga", kind: "text", required: true, span: 2 }} value={form.name} error={errors.name} onChange={(v) => (form = { ...form, name: v })} idPrefix="u" />
		<FieldInput field={{ name: "category", label: "Jenis lembaga", kind: "select", required: true, options: CATEGORY }} value={form.category} onChange={pickCategory} idPrefix="u" />
		{#if form.category === "DINIYAH"}
			<FieldInput field={{ name: "diniyah_type", label: "Jenis pendidikan diniyah", kind: "select", required: true, options: DINIYAH_TYPES, hint: "PDF dan SPM wajib berada di pondok pesantren; MDT boleh berdiri sendiri." }} value={form.diniyah_type} error={errors.diniyah_type} onChange={(v) => (form = { ...form, diniyah_type: v })} idPrefix="u" />
			<FieldInput field={{ name: "parent_unit_id", label: "Pondok pesantren induk", kind: "select", required: requiresPesantren(form.diniyah_type), options: PESANTREN_UNITS }} value={form.parent_unit_id} error={errors.parent_unit_id} onChange={(v) => (form = { ...form, parent_unit_id: v })} idPrefix="u" />
		{/if}
		<FieldInput field={{ name: "calendar", label: "Kalender bulan & tahun", kind: "select", required: false, options: CALENDAR }} value={form.calendar} onChange={(v) => (form = { ...form, calendar: v })} idPrefix="u" />
		<FieldInput field={{ name: "npsn", label: "NPSN", kind: "text", required: false, hint: "Sekolah formal (Dinas Pendidikan)." }} value={form.npsn} error={errors.npsn} onChange={(v) => (form = { ...form, npsn: v })} idPrefix="u" />
		<FieldInput field={{ name: "nsm", label: "NSM", kind: "text", required: false, hint: "Madrasah formal (MI/MTs/MA)." }} value={form.nsm} error={errors.nsm} onChange={(v) => (form = { ...form, nsm: v })} idPrefix="u" />
		<FieldInput field={{ name: "nspp", label: "NSPP", kind: "text", required: false, hint: "Pondok pesantren." }} value={form.nspp} error={errors.nspp} onChange={(v) => (form = { ...form, nspp: v })} idPrefix="u" />
		<FieldInput field={{ name: "nsmd", label: "NSMD", kind: "text", required: false, hint: "Madrasah diniyah." }} value={form.nsmd} error={errors.nsmd} onChange={(v) => (form = { ...form, nsmd: v })} idPrefix="u" />
		<FieldInput field={{ name: "address", label: "Alamat", kind: "textarea", required: false, span: 2 }} value={form.address} onChange={(v) => (form = { ...form, address: v })} idPrefix="u" />
	</div>
	<div class="mt-3"><Banner tone="info">Istilah otomatis menyesuaikan jenis lembaga (mis. pesantren: santri, ustadz, halaqah).</Banner></div>
	{#snippet footer()}<Button onclick={() => (adding = false)}>Batal</Button><Button variant="primary" onclick={save}>Simpan</Button>{/snippet}
</Dialog>
