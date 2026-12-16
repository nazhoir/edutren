<script lang="ts">
	// Pindah lembaga & mutasi: alur antar lembaga yayasan (lulus SMP → SMA, SMA → STAI, siswa → santri)
	// dengan NIY tetap dan nomor induk baru di lembaga tujuan; plus mutasi keluar/masuk sekolah lain.
	import { dateId, isoDate } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { nextNumber } from "../../data/domain";
	import { ALL_UNITS, UNITS, unitInfo, unitName } from "../../data/units";
	import { availableActions, type RowAction } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	const COLUMNS: [string, string[]][] = [
		["Diajukan", ["DRAFT", "SUBMITTED"]],
		["Disetujui asal", ["APPROVED"]],
		["Diterima tujuan", ["RECEIVED"]],
		["Selesai", ["DONE"]],
		["Ditolak / batal", ["REJECTED", "CANCELLED"]],
	];
	let tab = $state("keluar");
	let target = $state<Row[]>([]);
	let action = $state<RowAction | null>(null);
	let wizard = $state(false);
	let step = $state(1);
	let pool = $state<"GRADUATED" | "ACTIVE">("GRADUATED");
	let term = $state("");
	let chosen = $state<string[]>([]);
	let dest = $state({ unit: "", group: "", date: isoDate(new Date(Date.UTC(2027, 0, 4))), reason: "" });
	let wizardError = $state("");

	const unit = $derived(demo.activeUnitId);
	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin ACADEMIC_READ.");
		return db.where("stu_transfers", (t) => unit === ALL_UNITS || (tab === "keluar" ? t.from_unit_id === unit || (t.kind === "OUT" && t.scope_id === unit) : tab === "masuk" ? t.to_unit_id === unit || (t.kind === "IN" && t.scope_id === unit) : t.from_unit_id === unit || t.to_unit_id === unit || t.scope_id === unit));
	}, { isEmpty: (rows) => rows.length === 0 });

	const candidates = $derived(db.where("mod_students", (s) => (unit === ALL_UNITS || s.scope_id === unit) && s.status === pool && (!term.trim() || String(s.full_name).toLowerCase().includes(term.trim().toLowerCase()))).slice(0, 40));
	const destGroups = $derived(dest.unit ? db.where("edu_study_groups", (g) => g.scope_id === dest.unit && g.group_type === "PRIMARY_HOMEROOM") : []);

	function student(t: Row): Row | undefined {
		return db.get("mod_students", t.student_id);
	}

	function openWizard() {
		if (unit === ALL_UNITS) {
			demo.toast("Pilih lembaga asal di bilah atas", "info", "Mutasi diajukan oleh lembaga asal.");
			return;
		}
		wizard = true;
		step = 1;
		chosen = [];
		wizardError = "";
		dest = { unit: unit === "unit-smp" ? "unit-sma" : unit === "unit-sma" ? "unit-stai" : "unit-sma", group: "", date: "2027-01-04", reason: "" };
	}

	function next() {
		wizardError = "";
		if (step === 1 && chosen.length === 0) return void (wizardError = "Pilih minimal satu peserta didik.");
		if (step === 2) {
			if (!dest.unit) return void (wizardError = "Pilih lembaga tujuan.");
			if (dest.unit === unit) return void (wizardError = "Lembaga tujuan harus berbeda dari lembaga asal.");
		}
		step++;
	}

	async function submit() {
		const reason = dest.reason.trim() || `Melanjutkan ke ${unitName(dest.unit)}${pool === "GRADUATED" ? " setelah lulus" : ""}`;
		const res = await perform(() => {
			for (const id of chosen) {
				const s = db.get("mod_students", id);
				if (!s) continue;
				db.insert("stu_transfers", { scope_type: "INSTITUTION", scope_id: unit, transfer_number: nextNumber(unit, "TRANSFER", {}), student_id: id, kind: "INTERNAL", from_unit_id: unit, to_unit_id: dest.unit, to_group_id: dest.group || null, school_name: null, reason, effective_on: dest.date, new_member_number: null, document_key: null, status: "SUBMITTED" });
			}
		}, { success: `${chosen.length} pengajuan pindah ke ${unitName(dest.unit)} dibuat; menunggu persetujuan kepala ${unitInfo(unit)?.short ?? "lembaga asal"}.` });
		if (res.ok) {
			wizard = false;
			tab = "keluar";
		}
	}
</script>

<PageHeader title={view.label} description="Pindah antar lembaga yayasan tanpa input ulang: orang, NIK, dan NIY tetap; nomor induk lembaga tujuan terbit otomatis saat diterima." icon="repeat" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}
		<Button href="/demo/admin/modules/{module.code}/mutasi/baru" icon="send">Mutasi keluar/masuk sekolah lain</Button>
		{#if demo.can("ACADEMIC_WRITE")}<Button variant="primary" icon="repeat" onclick={openWizard}>Pindahkan ke lembaga lain</Button>{/if}
	{/snippet}
</PageHeader>

<Tabs tabs={[{ key: "keluar", label: unit === ALL_UNITS ? "Semua mutasi" : `Keluar dari ${unitInfo(unit)?.short}` }, { key: "masuk", label: unit === ALL_UNITS ? "—" : `Masuk ke ${unitInfo(unit)?.short}` }]} active={tab} onChange={(k) => (tab = k)} />

<QueryView {query} skeleton="cards" emptyTitle="Belum ada mutasi" emptyDescription="Pindahkan lulusan atau peserta didik ke lembaga lain dalam yayasan.">
	{#snippet children(rows)}
		<div class="grid gap-3 lg:grid-cols-5">
			{#each COLUMNS as [label, statuses] (label)}
				{@const list = rows.filter((r) => statuses.includes(String(r.status)))}
				<section class="min-w-0 rounded-lg bg-slate-100/70 p-2" aria-label={label}>
					<h2 class="flex items-center justify-between px-1 pb-2 text-xs font-semibold tracking-wide text-slate-600 uppercase">{label}<span class="rounded-full bg-white px-2 text-slate-700">{list.length}</span></h2>
					<ul class="space-y-2">
						{#each list as t (t.id)}
							{@const s = student(t)}
							{@const acts = availableActions("stu_transfers", t).filter((a) => demo.can(a.permission))}
							<li class="rounded-md border border-slate-200 bg-white p-3 shadow-sm">
								<a href="/demo/admin/modules/{module.code}/mutasi/{t.id}" class="block text-sm font-semibold break-words text-slate-900 hover:text-teal-800">{s?.full_name ?? "—"}</a>
								<p class="font-mono text-[11px] text-slate-500">NIY {db.get("core_persons", s?.person_id)?.foundation_number ?? "—"}</p>
								<p class="mt-1 flex flex-wrap items-center gap-1 text-xs text-slate-700">{t.kind === "OUT" ? unitName(t.scope_id) : unitName(t.from_unit_id ?? t.school_name)}<Icon name="arrow-right" size={12} />{t.kind === "OUT" ? String(t.school_name ?? "sekolah lain") : unitName(t.to_unit_id)}</p>
								<p class="mt-1 text-xs text-slate-500">{enumLabel(t.kind)} · {t.effective_on ? dateId(t.effective_on) : "—"}</p>
								{#if t.new_member_number}<p class="mt-1 text-xs">Nomor induk baru: <span class="font-mono font-semibold">{t.new_member_number}</span></p>{/if}
								<div class="mt-2 flex flex-wrap gap-1"><StatusBadge value={t.status} />{#each acts.slice(0, 2) as a (a.key)}<Button size="sm" variant={a.tone === "danger" ? "danger" : a.tone === "neutral" ? "ghost" : "subtle"} onclick={() => { target = [t]; action = a; }}>{a.label}</Button>{/each}</div>
							</li>
						{:else}
							<li class="px-1 py-2 text-xs text-slate-500">Kosong</li>
						{/each}
					</ul>
				</section>
			{/each}
		</div>
	{/snippet}
</QueryView>

<ActionDialog table="stu_transfers" rows={target} {action} onClose={() => (action = null)} />

<Dialog open={wizard} size="lg" title="Pindahkan ke lembaga lain — langkah {step} dari 3" description="Dari {unitName(unit)}" onClose={() => (wizard = false)}>
	{#if step === 1}
		<div class="mb-3 flex flex-wrap gap-2">
			<div class="flex rounded-md border border-slate-300 p-0.5" role="radiogroup" aria-label="Sumber">
				{#each [["GRADUATED", "Lulusan"], ["ACTIVE", "Peserta didik aktif"]] as [v, l] (v)}<button type="button" role="radio" aria-checked={pool === v} class="min-h-9 rounded px-3 text-sm {pool === v ? 'bg-teal-700 text-white' : 'text-slate-700'}" onclick={() => { pool = v as "GRADUATED"; chosen = []; }}>{l}</button>{/each}
			</div>
			<input type="search" bind:value={term} placeholder="Cari nama" aria-label="Cari peserta didik" class="min-h-10 min-w-40 flex-1 rounded-md border border-slate-300 px-3 text-sm" />
		</div>
		<ul class="max-h-80 divide-y divide-slate-100 overflow-y-auto rounded-md border border-slate-200">
			{#each candidates as s (s.id)}
				<li><label class="flex cursor-pointer items-center gap-3 px-3 py-2 hover:bg-slate-50"><input type="checkbox" class="size-4 accent-teal-700" checked={chosen.includes(s.id)} onchange={() => (chosen = chosen.includes(s.id) ? chosen.filter((x) => x !== s.id) : [...chosen, s.id])} /><span class="min-w-0 flex-1"><span class="block truncate text-sm">{s.full_name}</span><span class="block truncate text-xs text-slate-500">{s.grade} · {s.nis} · NIY {db.get("core_persons", s.person_id)?.foundation_number ?? "belum terbit"}</span></span></label></li>
			{:else}
				<li class="px-3 py-4 text-sm text-slate-500">Tidak ada {pool === "GRADUATED" ? "lulusan" : "peserta didik aktif"} yang cocok.</li>
			{/each}
		</ul>
		<p class="mt-2 text-xs text-slate-500">{chosen.length} dipilih</p>
	{:else if step === 2}
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="text-sm sm:col-span-2"><span class="mb-1 block font-medium">Lembaga tujuan <span class="text-rose-600">*</span></span><select bind:value={dest.unit} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3">{#each UNITS.filter((u) => u.id !== unit) as u (u.id)}<option value={u.id}>{u.name}</option>{/each}</select></label>
			<label class="text-sm"><span class="mb-1 block font-medium">Rombel/kelas tujuan</span><select bind:value={dest.group} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3"><option value="">Ditentukan lembaga tujuan</option>{#each destGroups as g (g.id)}<option value={g.id}>{g.name}</option>{/each}</select></label>
			<label class="text-sm"><span class="mb-1 block font-medium">Tanggal efektif</span><input type="date" bind:value={dest.date} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
			<label class="text-sm sm:col-span-2"><span class="mb-1 block font-medium">Alasan</span><input bind:value={dest.reason} placeholder="Melanjutkan ke {unitName(dest.unit)} setelah lulus" class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
		</div>
	{:else}
		<ul class="space-y-2 text-sm text-slate-700">
			<li class="flex gap-2"><Icon name="users" size={16} class="mt-0.5 text-teal-700" /><span><b>{chosen.length}</b> peserta didik dari {unitName(unit)} ke <b>{unitName(dest.unit)}</b>, efektif {dateId(dest.date)}.</span></li>
			<li class="flex gap-2"><Icon name="hash" size={16} class="mt-0.5 text-teal-700" />NIY yayasan dan data orang (NIK, wali, dokumen) tetap — tidak diketik ulang.</li>
			<li class="flex gap-2"><Icon name="id-card" size={16} class="mt-0.5 text-teal-700" />Nomor induk {unitInfo(dest.unit)?.category === "HIGHER_ED" ? "mahasiswa (NIM)" : unitInfo(dest.unit)?.category === "PESANTREN" ? "santri" : "siswa"} baru terbit saat lembaga tujuan menerima.</li>
			<li class="flex gap-2"><Icon name="check-circle" size={16} class="mt-0.5 text-teal-700" />Alur: diajukan → disetujui kepala {unitInfo(unit)?.short} → diterima {unitInfo(dest.unit)?.short} → diterapkan.</li>
		</ul>
		<div class="mt-3"><Banner tone="info">Akun portal yang sama dipakai; peserta didik/wali melihat switch lembaga setelah diterapkan.</Banner></div>
	{/if}
	{#if wizardError}<p class="mt-3 text-sm text-rose-700" role="alert">{wizardError}</p>{/if}
	{#snippet footer()}
		{#if step > 1}<Button onclick={() => step--}>Kembali</Button>{/if}
		{#if step < 3}<Button variant="primary" onclick={next}>Lanjut</Button>{:else}<Button variant="primary" icon="send" onclick={submit}>Ajukan {chosen.length} mutasi</Button>{/if}
	{/snippet}
</Dialog>
