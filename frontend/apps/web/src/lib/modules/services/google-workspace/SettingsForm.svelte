<script lang="ts">
// How accounts of this workspace are addressed, reset, and closed.
import { onMount } from "svelte";
import { session } from "#lib";
import {
	controlClass,
	controlMonoClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../../shared/ui/form/control";
import { Banner, Button } from "../../../shared/ui/index";
import {
	errorText,
	gws,
	type OrgUnit,
	type Overview,
	unitChoices,
	unitName,
} from "./api";

interface Props {
	overview: Overview;
	canWrite: boolean;
	foundation: boolean;
	/** The institution belongs to a foundation that could look along. */
	inFoundation: boolean;
	onSaved: () => void;
}
const { overview, canWrite, foundation, inFoundation, onSaved }: Props =
	$props();
const api = gws(session.client);

// svelte-ignore state_referenced_locally
let form = $state({ ...overview.settings });
let units = $state.raw<OrgUnit[]>([]);
let saving = $state(false);
let error = $state<string | null>(null);

const connection = $derived(overview.connection);
const root = $derived(connection?.org_unit_path ?? "/");
const changed = $derived(
	JSON.stringify(form) !== JSON.stringify(overview.settings),
);
const choices = (chosen: string | null) =>
	unitChoices(chosen ? [...units, { name: chosen, path: chosen }] : units, root);

async function save() {
	saving = true;
	error = null;
	try {
		await api.saveSettings({
			...form,
			suspend_after_days: Number(form.suspend_after_days) || 0,
			staff_domain: form.staff_domain || null,
			student_domain: form.student_domain || null,
			staff_org_unit: form.staff_org_unit || null,
			student_org_unit: form.student_org_unit || null,
		});
		onSaved();
	} catch (e) {
		error = errorText(e, "Pengaturan gagal disimpan.");
	} finally {
		saving = false;
	}
}

onMount(async () => {
	units = await api.orgUnits().catch(() => []);
});
</script>

{#snippet toggle(label: string, hint: string, on: boolean, change: (on: boolean) => void)}
	<label class="flex min-h-11 cursor-pointer items-start gap-3 py-2 text-sm">
		<input type="checkbox" class="mt-0.5 size-5 shrink-0 accent-teal-700" checked={on} onchange={(e) => change(e.currentTarget.checked)} />
		<span><span class="block font-medium text-slate-900">{label}</span><span class="block text-slate-600">{hint}</span></span>
	</label>
{/snippet}

{#snippet addressing(title: string, who: "staff" | "student")}
	<fieldset class="space-y-3">
		<legend class="mb-2 text-sm font-semibold text-slate-900">{title}</legend>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Domain</span>
			<select class={controlClass} value={form[`${who}_domain`] ?? ""} onchange={(e) => (form[`${who}_domain`] = e.currentTarget.value || null)}>
				<option value="">Domain utama (@{connection?.domains[0]})</option>
				{#each connection?.domains ?? [] as domain (domain)}<option value={domain}>@{domain}</option>{/each}
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Pola alamat</span>
			<input class={controlMonoClass} required spellcheck="false" autocapitalize="off" aria-describedby="pattern-guide" bind:value={form[`${who}_pattern`]} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Unit organisasi untuk akun baru</span>
			<select class={controlClass} value={form[`${who}_org_unit`] ?? ""} onchange={(e) => (form[`${who}_org_unit`] = e.currentTarget.value || null)}>
				<option value="">Unit utama</option>
				{#each choices(form[`${who}_org_unit`]).filter((path) => path !== root) as path (path)}<option value={path}>{unitName(path)}</option>{/each}
			</select>
		</label>
	</fieldset>
{/snippet}

<form class="rounded-lg border border-slate-200 bg-white p-4 sm:p-5" onsubmit={(e) => { e.preventDefault(); void save(); }}>
	<fieldset disabled={!canWrite} class="space-y-6">
		<h2 class="text-base font-semibold text-slate-900">Pengaturan akun</h2>
		{#if error}<Banner tone="danger">{error}</Banner>{/if}
		<div class="grid gap-6 {foundation ? '' : 'sm:grid-cols-2'}">
			{#if !foundation}{@render addressing("Alamat siswa", "student")}{/if}
			{@render addressing("Alamat pegawai", "staff")}
		</div>
		<p id="pattern-guide" class="text-sm text-slate-600">Pola bisa memakai {"{depan}"} dan {"{belakang}"} untuk nama, {"{nama}"} untuk nama lengkap, dan {"{nomor}"} untuk NIS atau NIP. Contoh: {"{depan}.{belakang}"} menjadi budi.santoso.</p>

		<div class="divide-y divide-slate-200 border-y border-slate-200">
			{@render toggle("Atur ulang kata sandi perlu persetujuan admin", "Bila mati, pemilik akun langsung mengatur ulang setelah memasukkan kata sandi Edutren.", form.reset_needs_approval, (on) => (form.reset_needs_approval = on))}
			{@render toggle("Terima pengajuan alamat email", "Yang belum punya email bisa mengajukannya dari Profil. Akun dibuat setelah admin menyetujui.", form.claims_enabled, (on) => (form.claims_enabled = on))}
			{@render toggle("Tangguhkan akun yang pemiliknya keluar atau lulus", "Admin diberi tahu lebih dulu. Akun yang diaktifkan lagi oleh admin tidak ditangguhkan ulang.", form.auto_suspend, (on) => (form.auto_suspend = on))}
			{#if inFoundation}{@render toggle("Izinkan yayasan melihat daftar akun", "Bila mati, yayasan hanya melihat jumlahnya. Kunci akses tidak pernah terlihat.", form.foundation_can_view, (on) => (form.foundation_can_view = on))}{/if}
		</div>
		{#if form.auto_suspend}
			<label class="{fieldLabelClass} max-w-60">
				<span class={fieldLabelTextClass}>Tangguhkan setelah (hari)</span>
				<input class={controlClass} type="number" min="0" max="365" required bind:value={form.suspend_after_days} />
			</label>
		{/if}
		{#if canWrite}<Button type="submit" variant="primary" disabled={!changed} loading={saving}>Simpan pengaturan</Button>{/if}
	</fieldset>
</form>
