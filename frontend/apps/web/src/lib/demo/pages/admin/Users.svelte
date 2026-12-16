<script lang="ts">
	// Pengguna ruang kerja: undang (NIK → data orang), peran hanya dari modul aktif, status akun.
	import { maskNik, relative } from "../../core/format";
	import { availableRoles, roleByCode } from "../../core/permissions";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { enumValues } from "../../data/schema";
	import { userInUnit } from "../../data/scope";
	import { ALL_UNITS, unitInfo, unitName } from "../../data/units";
	import { availableActions, type RowAction } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Avatar from "../../ui/Avatar.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import EntityPicker from "../../ui/form/EntityPicker.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";

	let tab = $state("");
	let q = $state("");
	let role = $state("");
	let everywhere = $state(false);
	let inviting = $state(false);
	let invite = $state<{ personId: string | null; name: string; email: string; role: string }>({ personId: null, name: "", email: "", role: "" });
	let inviteErrors = $state<Record<string, string>>({});
	let action = $state<RowAction | null>(null);
	let target = $state<Row[]>([]);

	const roles = $derived(availableRoles(demo.active, demo.activeUnitId));
	const query = createQuery(() => {
		if (!demo.can("MANAGE")) throw new ApiError(403, "PERMISSION_DENIED", "Pengelolaan pengguna memerlukan izin MANAGE.");
		const term = q.trim().toLowerCase();
		const unit = everywhere ? ALL_UNITS : demo.activeUnitId;
		return db.where("core_users", (u) => (!tab || u.status === tab) && (!role || u.role_code === role) && userInUnit(u.id, unit) && (!term || `${String(u.display_name)} ${String(u.email)} ${String(db.get("core_persons", u.person_id)?.foundation_number ?? "")}`.toLowerCase().includes(term)));
	});
	const counts = $derived(Object.fromEntries(enumValues("core_users", "status").map((s) => [s, db.count("core_users", (u) => u.status === s)])));

	function pickPerson(id: string | null) {
		const p = id ? db.get("core_persons", id) : undefined;
		invite = { ...invite, personId: id, name: p ? String(p.full_name) : invite.name, email: p && !invite.email ? String(p.email ?? "") : invite.email };
	}

	async function sendInvite() {
		const e: Record<string, string> = {};
		if (!invite.personId) e.person = "Pilih data orang berdasarkan NIK (wajib sejak 2026-12-11).";
		if (!/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(invite.email)) e.email = "Format e-mail tidak valid.";
		if (db.first("core_users", (u) => u.email === invite.email)) e.email = "E-mail sudah dipakai pengguna lain (EMAIL_TAKEN).";
		if (!invite.role) e.role = "Pilih peran.";
		inviteErrors = e;
		if (Object.keys(e).length) return;
		const res = await perform(() => db.insert("core_users", { display_name: invite.name, email: invite.email, person_id: invite.personId, role_code: invite.role, status: "INVITED", is_superadmin: false, last_login_at: null }), { success: "Undangan terkirim; tautan aktivasi berlaku 7 hari." });
		if (res.ok) {
			inviting = false;
			invite = { personId: null, name: "", email: "", role: "" };
		}
	}
</script>

<PageHeader title="Pengguna & penugasan" description="Setiap akun terhubung ke satu NIK dan satu NIY; akun dapat bertugas di beberapa lembaga sekaligus." icon="users" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: "Pengguna" }]}>
	{#snippet actions()}{#if demo.can("MANAGE")}<Button variant="primary" icon="user-plus" onclick={() => (inviting = true)}>Undang pengguna</Button>{/if}{/snippet}
</PageHeader>

<Tabs tabs={[{ key: "", label: "Semua", count: db.count("core_users") }, ...enumValues("core_users", "status").map((s) => ({ key: s, label: s === "ACTIVE" ? "Aktif" : s === "INVITED" ? "Diundang" : s === "LOCKED" ? "Terkunci" : "Nonaktif", count: counts[s] }))]} active={tab} onChange={(k) => (tab = k)} />
<div class="mb-3 flex flex-wrap gap-2">
	<div class="relative min-w-60 flex-1"><Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" /><input type="search" bind:value={q} placeholder="Cari nama atau e-mail" aria-label="Cari pengguna" class="min-h-11 w-full rounded-md border border-slate-300 py-2 pr-3 pl-9 text-sm" /></div>
	<label class="sr-only" for="u-role">Peran</label>
	<select id="u-role" bind:value={role} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm"><option value="">Semua peran</option>{#each roles as r}<option value={r.code}>{r.label}</option>{/each}</select>
	{#if demo.activeUnitId !== ALL_UNITS}<label class="flex min-h-11 items-center gap-2 rounded-md border border-slate-300 bg-white px-3 text-sm"><input type="checkbox" bind:checked={everywhere} class="size-4 accent-teal-700" />Semua lembaga (bukan hanya {unitInfo(demo.activeUnitId)?.short})</label>{/if}
</div>

<QueryView {query} skeleton="list" emptyTitle="Tidak ada pengguna" emptyDescription="Tidak ada pengguna yang cocok dengan filter.">
	{#snippet children(users)}
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each users.slice(0, 60) as u (u.id)}
				{@const person = db.get("core_persons", u.person_id)}
				{@const acts = availableActions("core_users", u).filter((a) => demo.can(a.permission))}
				{@const ms = db.where("core_context_memberships", (m) => m.user_id === u.id && m.is_active === true)}
				<li class="flex flex-wrap items-center gap-3 px-3 py-3 sm:px-4">
					<Avatar name={String(u.display_name)} size="sm" />
					<a href="/demo/admin/users/{u.id}" class="min-w-0 flex-1"><span class="block truncate text-sm font-medium text-slate-900 hover:text-teal-800">{u.display_name}{#if u.is_superadmin}<span class="ml-1 rounded bg-slate-900 px-1.5 text-[10px] text-white">superadmin</span>{/if}</span><span class="block truncate text-xs text-slate-500">{u.email} · {roleByCode(String(u.role_code)).label}{person ? ` · NIK ${maskNik(person.nik)}` : " · NIK belum terhubung"}</span><span class="mt-1 flex flex-wrap gap-1">{#if person?.foundation_number}<span class="rounded bg-teal-50 px-1.5 font-mono text-[10px] text-teal-900">NIY {person.foundation_number}</span>{/if}{#each ms.slice(0, 4) as m (m.id)}<span class="rounded bg-slate-100 px-1.5 text-[10px] text-slate-700">{m.scope_type === "FOUNDATION" ? "Yayasan" : (unitInfo(String(m.unit_id))?.short ?? unitName(m.unit_id))}{m.member_number ? ` · ${m.member_number}` : ""}</span>{/each}{#if ms.length > 4}<span class="text-[10px] text-slate-500">+{ms.length - 4}</span>{/if}</span></a>
					<span class="hidden text-xs text-slate-500 md:block">{u.last_login_at ? `Masuk ${relative(u.last_login_at)}` : "Belum pernah masuk"}</span>
					<StatusBadge value={u.status} />
					{#each acts.slice(0, 1) as a (a.key)}<Button size="sm" variant={a.tone === "danger" ? "danger" : "subtle"} onclick={() => { target = [u]; action = a; }}>{a.label}</Button>{/each}
				</li>
			{/each}
		</ul>
		{#if users.length > 60}<p class="mt-2 text-center text-xs text-slate-500">Menampilkan 60 dari {users.length}; persempit dengan pencarian.</p>{/if}
	{/snippet}
</QueryView>

<ActionDialog table="core_users" rows={target} {action} onClose={() => (action = null)} />
<Dialog open={inviting} title="Undang pengguna" description="Pengguna menerima tautan aktivasi sekali pakai (7 hari)." onClose={() => (inviting = false)}>
	<div class="space-y-4">
		<div><label class="mb-1 block text-sm font-medium" for="inv-person">Data orang (NIK) <span class="text-rose-600">*</span></label><EntityPicker id="inv-person" table="core_persons" value={invite.personId} onChange={pickPerson} invalid={!!inviteErrors.person} />{#if inviteErrors.person}<p class="mt-1 text-xs text-rose-700">{inviteErrors.person}</p>{/if}<p class="mt-1 text-xs text-slate-500">NIK menghubungkan akun ke data pegawai/siswa/wali di semua modul — tidak perlu input ulang nama.</p></div>
		<div><label class="mb-1 block text-sm font-medium" for="inv-name">Nama tampil</label><input id="inv-name" bind:value={invite.name} class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" /></div>
		<div><label class="mb-1 block text-sm font-medium" for="inv-email">E-mail <span class="text-rose-600">*</span></label><input id="inv-email" type="email" bind:value={invite.email} class="min-h-11 w-full rounded-md border px-3 text-sm {inviteErrors.email ? 'border-rose-400' : 'border-slate-300'}" />{#if inviteErrors.email}<p class="mt-1 text-xs text-rose-700">{inviteErrors.email}</p>{/if}</div>
		<div><label class="mb-1 block text-sm font-medium" for="inv-role">Peran <span class="text-rose-600">*</span></label><select id="inv-role" bind:value={invite.role} class="min-h-11 w-full rounded-md border px-3 text-sm {inviteErrors.role ? 'border-rose-400' : 'border-slate-300'}"><option value="">— Pilih peran —</option>{#each roles as r}<option value={r.code}>{r.label}{r.module ? "" : " (inti)"}</option>{/each}</select>{#if inviteErrors.role}<p class="mt-1 text-xs text-rose-700">{inviteErrors.role}</p>{/if}</div>
		<Banner tone="info">{roles.length} peran tersedia dari {demo.active.size} modul aktif. Nonaktifkan modul di Katalog untuk melihat daftar menyusut.</Banner>
	</div>
	{#snippet footer()}<Button onclick={() => (inviting = false)}>Batal</Button><Button variant="primary" icon="send" onclick={sendInvite}>Kirim undangan</Button>{/snippet}
</Dialog>
