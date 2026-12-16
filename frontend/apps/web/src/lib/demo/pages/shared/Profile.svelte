<script lang="ts">
	// Profil saya (semua area): data orang dari NIK, ubah kontak, ganti kata sandi, sesi perangkat.
	import { goto } from "$app/navigation";
	import { dateId, maskNik } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { demo } from "../../state/demo.svelte";
	import { perform } from "../../state/query.svelte";
	import Avatar from "../../ui/Avatar.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";

	interface Props {
		userId: string;
		home: string;
		roleLabel: string;
	}

	const { userId, home, roleLabel }: Props = $props();
	const user = $derived(db.get("core_users", userId));
	const person = $derived(user ? db.get("core_persons", user.person_id) : undefined);
	let phone = $state("");
	const PW_FIELDS = [
		["current", "Kata sandi saat ini"],
		["next", "Kata sandi baru"],
		["confirm", "Ulangi kata sandi baru"],
	] as const;
	let pw = $state<Record<string, string>>({ current: "", next: "", confirm: "" });
	let pwErrors = $state<Record<string, string>>({});

	$effect(() => {
		phone = String(person?.phone ?? "");
	});

	async function saveContact() {
		if (!/^08\d{8,12}$/.test(phone)) return demo.toast("Nomor telepon tidak valid", "danger", "Gunakan format 08xxxxxxxxxx.");
		// Ambil nilai sebelum menunggu: pengguna bisa berpindah halaman selama latensi simulasi.
		const personId = person?.id;
		const value = phone;
		if (!personId) return;
		await perform(() => db.update("core_persons", personId, { phone: value }), { success: "Kontak diperbarui." });
	}

	async function changePassword() {
		const e: Record<string, string> = {};
		if (!pw.current) e.current = "Isi kata sandi saat ini.";
		if ((pw.next ?? "").length < 10) e.next = "Minimal 10 karakter.";
		else if (!/[A-Za-z]/.test(pw.next ?? "") || !/\d/.test(pw.next ?? "")) e.next = "Gabungkan huruf dan angka.";
		if (pw.next !== pw.confirm) e.confirm = "Konfirmasi tidak sama.";
		if (pw.current === "salah123") e.current = "Kata sandi saat ini salah (INVALID_CREDENTIALS).";
		pwErrors = e;
		if (Object.keys(e).length) return;
		const res = await perform(() => true, { success: "Kata sandi diganti; sesi di perangkat lain dikeluarkan." });
		if (res.ok) pw = { current: "", next: "", confirm: "" };
	}
</script>

<PageHeader title="Profil saya" crumbs={[{ label: "Beranda", href: home }, { label: "Profil" }]} icon="user" />

<div class="grid gap-4 lg:grid-cols-3">
	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<div class="flex items-center gap-3"><Avatar name={String(user?.display_name ?? "?")} size="lg" /><div><p class="font-semibold">{user?.display_name}</p><p class="text-xs text-slate-500">{roleLabel}</p><p class="text-xs text-slate-500">{user?.email}</p></div></div>
		<h2 class="mt-4 text-sm font-semibold">Data orang</h2>
		{#if person}
			<dl class="mt-2 space-y-1 text-sm"><div class="flex justify-between gap-2"><dt class="text-slate-500">NIK</dt><dd class="font-mono">{maskNik(person.nik)}</dd></div><div class="flex justify-between gap-2"><dt class="text-slate-500">Lahir</dt><dd>{person.birth_place}, {dateId(person.birth_date)}</dd></div><div class="flex justify-between gap-2"><dt class="text-slate-500">Alamat</dt><dd class="text-right">{person.address}</dd></div></dl>
			<p class="mt-2 text-xs text-slate-500">Koreksi NIK/nama/tanggal lahir diajukan ke admin (data dipakai bersama semua modul).</p>
		{:else}<Banner tone="warning">Akun belum terhubung ke NIK.</Banner>{/if}
	</section>
	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<h2 class="text-sm font-semibold">Kontak</h2>
		<label class="mt-3 block text-sm"><span class="mb-1 block font-medium">Nomor HP</span><input bind:value={phone} inputmode="tel" class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
		<div class="mt-3"><Button onclick={saveContact}>Simpan kontak</Button></div>
		<h2 class="mt-6 text-sm font-semibold">Sesi</h2>
		<p class="mt-1 text-sm text-slate-600">Masuk di 2 perangkat.</p>
		<div class="mt-2 flex gap-2"><Button variant="danger" icon="logout" onclick={() => { demo.toast("Keluar dari semua perangkat", "info"); void goto("/demo/login"); }}>Keluar dari semua</Button></div>
	</section>
	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<h2 class="text-sm font-semibold">Ganti kata sandi</h2>
		<div class="mt-3 space-y-3">
			{#each PW_FIELDS as [key, label]}
				<label class="block text-sm"><span class="mb-1 block font-medium">{label}</span><input type="password" autocomplete={key === "current" ? "current-password" : "new-password"} value={pw[key]} oninput={(e) => (pw = { ...pw, [key]: (e.currentTarget as HTMLInputElement).value })} class="min-h-11 w-full rounded-md border px-3 {pwErrors[key] ? 'border-rose-400' : 'border-slate-300'}" />{#if pwErrors[key]}<span class="mt-1 block text-xs text-rose-700" role="alert">{pwErrors[key]}</span>{/if}</label>
			{/each}
			<p class="text-xs text-slate-500">Tips demo: isi "salah123" sebagai sandi saat ini untuk melihat galat.</p>
			<Button variant="primary" onclick={changePassword}>Ganti kata sandi</Button>
		</div>
	</section>
</div>
