<script lang="ts">
	import { dateId, dateTimeId, maskNik, relative } from "../../core/format";
	import { ALL_PERMISSIONS, availableRoles, PERMISSION_LABELS, roleByCode } from "../../core/permissions";
	import type { Row } from "../../core/types";
	import { getRow } from "../../data/api";
	import { db } from "../../data/db.svelte";
	import { ensureFoundationNumber, nextNumber } from "../../data/domain";
	import { UNITS, unitInfo, unitName } from "../../data/units";
	import { availableActions, type RowAction } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Avatar from "../../ui/Avatar.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Timeline from "../../ui/Timeline.svelte";
	import PersonDocuments from "../../widgets/PersonDocuments.svelte";

	interface Props {
		id: string;
	}

	const { id }: Props = $props();
	let action = $state<RowAction | null>(null);
	let target = $state<Row[]>([]);
	let roleDraft = $state("");

	const query = createQuery(() => {
		if (!demo.can("MANAGE")) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin MANAGE.");
		return getRow("core_users", id);
	});
	const LINKED: [string, string, string][] = [["mod_employees", "Pegawai", "/demo/admin/modules/employees/pegawai"], ["mod_students", "Peserta didik", "/demo/admin/modules/students/siswa"]];

	let assigning = $state(false);
	let assign = $state({ unit: "", role: "TEACHER", label: "" });
	let assignError = $state("");
	const memberships = $derived(db.where("core_context_memberships", (m) => m.user_id === id));

	async function addMembership(user: Row) {
		if (!assign.unit) return void (assignError = "Pilih lembaga.");
		if (!assign.label.trim()) return void (assignError = "Isi tugas/jabatan di lembaga tujuan.");
		if (memberships.some((m) => m.unit_id === assign.unit && m.is_active)) return void (assignError = "Pengguna sudah bertugas aktif di lembaga ini (MEMBERSHIP_EXISTS).");
		const res = await perform(() => {
			const number = nextNumber(assign.unit, "EMPLOYEE", { entryYear: new Date().getFullYear() });
			db.insert("core_context_memberships", { user_id: user.id, scope_type: "INSTITUTION", unit_id: assign.unit, role_code: assign.role, is_active: true, member_number: number, position_label: assign.label, starts_on: new Date().toISOString().slice(0, 10), ends_on: null, is_primary: false });
			ensureFoundationNumber(user.person_id);
		}, { success: `${String(user.display_name)} kini bertugas di ${unitName(assign.unit)}; switch lembaga muncul di bilah atas akunnya.` });
		if (res.ok) {
			assigning = false;
			assign = { unit: "", role: "TEACHER", label: "" };
			assignError = "";
		}
	}

	async function toggleMembership(m: Row) {
		await perform(() => db.update("core_context_memberships", m.id, { is_active: !m.is_active, ends_on: m.is_active ? new Date().toISOString().slice(0, 10) : null }), { success: m.is_active ? "Penugasan diakhiri; akses ke lembaga itu dicabut pada token berikutnya." : "Penugasan diaktifkan kembali." });
	}

	async function makePrimary(m: Row) {
		await perform(() => {
			for (const x of memberships) db.update("core_context_memberships", x.id, { is_primary: x.id === m.id });
		}, { success: `Lembaga utama: ${unitName(m.unit_id)} (dibuka pertama setelah masuk).` });
	}

	async function changeRole(user: Row) {
		await perform(() => db.update("core_users", user.id, { role_code: roleDraft }), { success: `Peran diubah ke ${roleByCode(roleDraft).label}; berlaku pada token berikutnya.` });
	}
</script>

<QueryView {query} skeleton="detail">
	{#snippet children(u)}
		{@const person = db.get("core_persons", u.person_id)}
		{@const role = roleByCode(String(u.role_code))}
		{@const photo = person ? db.first("core_person_documents", (d) => d.person_id === person.id && d.kind === "PHOTO") : undefined}
		{@const photoSrc = photo && String(photo.file_key).startsWith("data:") ? String(photo.file_key) : null}
		{@const acts = availableActions("core_users", u).filter((a) => demo.can(a.permission))}
		<PageHeader title={String(u.display_name)} description={String(u.email)} crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: "Pengguna", href: "/demo/admin/users" }, { label: String(u.display_name) }]}>
			{#snippet meta()}<StatusBadge value={u.status} size="md" /><span class="text-xs text-slate-500">{u.last_login_at ? `Terakhir masuk ${relative(u.last_login_at)}` : "Belum pernah masuk"}</span>{/snippet}
			{#snippet actions()}{#each acts as a (a.key)}<Button variant={a.tone === "danger" ? "danger" : "secondary"} onclick={() => { target = [u]; action = a; }}>{a.label}</Button>{/each}{/snippet}
		</PageHeader>
		<div class="grid gap-4 lg:grid-cols-3">
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<div class="flex items-center gap-3"><Avatar name={String(u.display_name)} size="lg" src={photoSrc} /><div><p class="font-semibold">{u.display_name}</p><p class="text-xs text-slate-500">{role.label}</p></div></div>
				<h3 class="mt-4 text-sm font-semibold">Data orang (NIK)</h3>
				{#if person}
					<dl class="mt-2 space-y-1 text-sm"><div class="flex justify-between gap-2"><dt class="text-slate-500">NIY yayasan</dt><dd class="font-mono">{#if person.foundation_number}{person.foundation_number}{:else}<button type="button" class="text-teal-800 underline" onclick={() => perform(() => ensureFoundationNumber(person.id), { success: "NIY diterbitkan." })}>Terbitkan</button>{/if}</dd></div><div class="flex justify-between"><dt class="text-slate-500">NIK</dt><dd class="font-mono">{maskNik(person.nik)}</dd></div><div class="flex justify-between"><dt class="text-slate-500">Lahir</dt><dd>{person.birth_place}, {dateId(person.birth_date)}</dd></div><div class="flex justify-between"><dt class="text-slate-500">Telepon</dt><dd>{person.phone}</dd></div></dl>
					<ul class="mt-3 space-y-1 text-sm">{#each LINKED as [table, label, base]}{@const linked = db.first(table, (r) => r.person_id === person.id)}{#if linked}<li><a class="inline-flex items-center gap-1 text-teal-800 hover:underline" href="{base}/{linked.id}"><Icon name="link" size={14} />{label}: {linked.full_name}</a></li>{/if}{/each}</ul>
				{:else}
					<p class="mt-2 text-sm text-amber-800">Akun belum terhubung ke NIK. Wajib dihubungkan sebelum akun dapat dipakai di modul.</p>
				{/if}
			</section>
			<section class="rounded-lg border border-slate-200 bg-white p-4 lg:col-span-2">
				<h3 class="text-sm font-semibold">Peran & izin</h3>
				<div class="mt-2 flex flex-wrap items-end gap-2">
					<label class="text-sm"><span class="mb-1 block text-xs text-slate-500">Peran</span><select class="min-h-11 rounded-md border border-slate-300 px-3" value={roleDraft || String(u.role_code)} onchange={(e) => (roleDraft = (e.currentTarget as HTMLSelectElement).value)}>{#each availableRoles(demo.active, demo.activeUnitId) as r}<option value={r.code}>{r.label}</option>{/each}</select></label>
					<Button reason={!roleDraft || roleDraft === u.role_code ? "Pilih peran lain lebih dulu." : null} onclick={() => changeRole(u)}>Simpan peran</Button>
				</div>
				<ul class="mt-3 grid gap-1.5 text-sm sm:grid-cols-2">{#each ALL_PERMISSIONS as p}<li class="flex items-center gap-2 {role.grants.includes(p) ? 'text-slate-900' : 'text-slate-400'}"><Icon name={role.grants.includes(p) ? "check" : "minus"} size={15} class={role.grants.includes(p) ? "text-emerald-600" : ""} />{PERMISSION_LABELS[p]}</li>{/each}</ul>
				<h3 class="mt-5 text-sm font-semibold">Sesi aktif</h3>
				<ul class="mt-2 divide-y divide-slate-100 text-sm">
					{#if u.status === "ACTIVE"}<li class="flex items-center justify-between py-2"><span><Icon name="monitor" size={15} class="mr-1 inline" />Chrome · Windows · 10.10.0.15 <span class="text-xs text-slate-500">({dateTimeId(u.last_login_at)})</span></span><Button size="sm" variant="ghost" onclick={() => demo.toast("Sesi dicabut", "info", "token_version dinaikkan; perangkat diminta masuk ulang.")}>Cabut</Button></li><li class="flex items-center justify-between py-2"><span><Icon name="smartphone" size={15} class="mr-1 inline" />Aplikasi Edutren · Android</span><Button size="sm" variant="ghost" onclick={() => demo.toast("Sesi dicabut", "info")}>Cabut</Button></li>{:else}<li class="py-2 text-slate-500">Tidak ada sesi aktif.</li>{/if}
				</ul>
			</section>
		</div>
		{#if person}<div class="mt-4"><PersonDocuments personId={person.id} /></div>{/if}
		<section class="mt-4 rounded-lg border border-slate-200 bg-white p-4" aria-labelledby="ms-title">
			<div class="flex flex-wrap items-center justify-between gap-2"><h3 id="ms-title" class="text-sm font-semibold">Penugasan lembaga ({memberships.filter((m) => m.is_active).length} aktif)</h3><Button size="sm" icon="plus" onclick={() => (assigning = true)}>Tugaskan ke lembaga lain</Button></div>
			<p class="mt-1 text-xs text-slate-500">Satu akun dapat bertugas di beberapa lembaga; pengguna berpindah lewat switch lembaga di bilah atas. Nomor induk lembaga berbeda per lembaga, NIY tetap.</p>
			<div class="mt-3 overflow-x-auto"><table class="w-full min-w-[640px] text-sm">
				<thead class="text-left text-xs text-slate-500"><tr><th class="py-2 pr-3">Lembaga</th><th class="py-2 pr-3">Tugas / peran</th><th class="py-2 pr-3">Nomor induk lembaga</th><th class="py-2 pr-3">Mulai</th><th class="py-2 pr-3">Status</th><th class="py-2"><span class="sr-only">Aksi</span></th></tr></thead>
				<tbody>
					{#each memberships as m (m.id)}
						<tr class="border-t border-slate-100">
							<td class="py-2 pr-3">{m.scope_type === "FOUNDATION" ? "Yayasan (semua lembaga)" : unitName(m.unit_id)}{#if m.is_primary}<span class="ml-1 rounded bg-teal-50 px-1 text-[10px] text-teal-900">utama</span>{/if}</td>
							<td class="py-2 pr-3">{m.position_label}<span class="block text-xs text-slate-500">{roleByCode(String(m.role_code)).label}</span></td>
							<td class="py-2 pr-3 font-mono text-xs">{m.member_number || "—"}</td>
							<td class="py-2 pr-3 text-xs">{m.starts_on ? dateId(m.starts_on) : "—"}</td>
							<td class="py-2 pr-3"><StatusBadge value={m.is_active ? "ACTIVE" : "ENDED"} /></td>
							<td class="py-2 text-right whitespace-nowrap">{#if m.is_active && !m.is_primary && m.scope_type !== "FOUNDATION"}<Button size="sm" variant="ghost" onclick={() => makePrimary(m)}>Jadikan utama</Button>{/if}<Button size="sm" variant="ghost" onclick={() => toggleMembership(m)}>{m.is_active ? "Akhiri" : "Aktifkan"}</Button></td>
						</tr>
					{:else}
						<tr><td colspan="6" class="py-3 text-sm text-slate-500">Belum ada penugasan.</td></tr>
					{/each}
				</tbody>
			</table></div>
		</section>
		<Dialog open={assigning} title="Tugaskan ke lembaga lain" description="Contoh: guru SMA yang juga mengajar diniyah di pondok atau dosen di STAI." onClose={() => (assigning = false)}>
			<div class="space-y-3">
				<label class="block text-sm"><span class="mb-1 block font-medium">Lembaga <span class="text-rose-600">*</span></span><select bind:value={assign.unit} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3"><option value="">— Pilih lembaga —</option>{#each UNITS as un (un.id)}<option value={un.id} disabled={memberships.some((m) => m.unit_id === un.id && m.is_active)}>{un.name}{memberships.some((m) => m.unit_id === un.id && m.is_active) ? " (sudah bertugas)" : ""}</option>{/each}</select></label>
				<label class="block text-sm"><span class="mb-1 block font-medium">Peran di lembaga itu</span><select bind:value={assign.role} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3">{#each availableRoles(demo.active, assign.unit || demo.activeUnitId).filter((r) => r.area === "admin" || r.area === "guru") as r}<option value={r.code}>{r.label}</option>{/each}</select></label>
				<label class="block text-sm"><span class="mb-1 block font-medium">Tugas / jabatan <span class="text-rose-600">*</span></span><input bind:value={assign.label} placeholder="mis. Ustadz Fiqih (Wustha), Dosen LB Statistik" class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
				{#if assign.unit}<p class="rounded bg-slate-50 px-3 py-2 text-xs text-slate-600">Nomor induk pegawai {unitInfo(assign.unit)?.short ?? ""} akan diterbitkan otomatis sesuai format lembaga.</p>{/if}
				{#if assignError}<p class="text-sm text-rose-700">{assignError}</p>{/if}
			</div>
			{#snippet footer()}<Button onclick={() => (assigning = false)}>Batal</Button><Button variant="primary" onclick={() => addMembership(u)}>Tugaskan</Button>{/snippet}
		</Dialog>
		<section class="mt-4 rounded-lg border border-slate-200 bg-white p-4"><h3 class="mb-3 text-sm font-semibold">Aktivitas</h3><Timeline rows={db.where("core_audit_logs", (l) => l.user_id === u.id)} limit={10} /></section>
		<ActionDialog table="core_users" rows={target} {action} onClose={() => (action = null)} />
	{/snippet}
</QueryView>
