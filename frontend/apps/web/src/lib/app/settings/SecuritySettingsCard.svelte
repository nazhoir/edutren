<script lang="ts">
import {
	EdutrenApiError,
	type SecuritySettingsInput,
} from "@edutren/api-client";
import { onMount } from "svelte";
import { session } from "#lib";
import Banner from "../../shared/ui/Banner.svelte";
import Button from "../../shared/ui/Button.svelte";
import { controlClass } from "../../shared/ui/form/control";

// F1.07: password and login lockout policy, superadmin only.
// The ranges match migration 096's CHECK and the server validation.
const FIELDS: {
	key: keyof SecuritySettingsInput;
	label: string;
	hint: string;
	min: number;
	max: number;
}[] = [
	{
		key: "password_min_length",
		label: "Panjang minimum sandi",
		hint: "8–128 karakter",
		min: 8,
		max: 128,
	},
	{
		key: "login_max_failures_account",
		label: "Gagal login per akun",
		hint: "3–50 kali sebelum akun dikunci",
		min: 3,
		max: 50,
	},
	{
		key: "login_max_failures_ip",
		label: "Gagal login per alamat IP",
		hint: "5–500 kali sebelum IP dikunci",
		min: 5,
		max: 500,
	},
	{
		key: "lockout_minutes",
		label: "Lama penguncian",
		hint: "1–1440 menit",
		min: 1,
		max: 1440,
	},
	{
		key: "audit_retention_days",
		label: "Lama simpan log audit",
		hint: "365–3650 hari; lebih lama dihapus otomatis",
		min: 365,
		max: 3650,
	},
	{
		key: "deleted_person_retention_days",
		label: "Anonimkan data orang terhapus setelah",
		hint: "7–3650 hari",
		min: 7,
		max: 3650,
	},
];

let form = $state<SecuritySettingsInput | null>(null);
let busy = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);

onMount(async () => {
	try {
		form = await session.client.securitySettings();
	} catch (err) {
		error =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal memuat setelan keamanan.";
	}
});

async function submit(event: SubmitEvent) {
	event.preventDefault();
	if (!form) return;
	busy = true;
	error = null;
	notice = null;
	try {
		form = await session.client.updateSecuritySettings({ ...form });
		notice = "Setelan keamanan tersimpan dan berlaku untuk login berikutnya.";
	} catch (err) {
		error =
			err instanceof EdutrenApiError
				? err.message
				: "Gagal menyimpan setelan keamanan.";
	} finally {
		busy = false;
	}
}
</script>

<section class="rounded-xl border border-slate-200 bg-white p-5" aria-labelledby="security-settings-title">
	<h2 id="security-settings-title" class="text-base font-semibold text-slate-900">Kebijakan sandi, login &amp; retensi data</h2>
	<p class="mt-1 text-sm text-slate-600">Berlaku untuk seluruh pengguna instalasi ini. Setiap perubahan tercatat di log audit.</p>
	{#if form}
		<form onsubmit={submit} class="mt-4 grid gap-4 sm:grid-cols-2">
			{#each FIELDS as field (field.key)}
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">{field.label}</span>
					<input type="number" min={field.min} max={field.max} required bind:value={form[field.key]} class={controlClass} />
					<span class="mt-1 block text-xs text-slate-500">{field.hint}</span>
				</label>
			{/each}
			<div class="sm:col-span-2">
				<Button type="submit" variant="primary" loading={busy}>Simpan kebijakan</Button>
			</div>
		</form>
	{/if}
	{#if error}
		<div class="mt-3"><Banner tone="danger">{error}</Banner></div>
	{/if}
	{#if notice}
		<div class="mt-3"><Banner tone="success">{notice}</Banner></div>
	{/if}
</section>
