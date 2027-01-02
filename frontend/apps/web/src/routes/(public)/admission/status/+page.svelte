<script lang="ts">
// Applicant home (`homeFor` the PPDB_APPLICANT role): the form until it is sent, then how far
// the committee is.
import type { AdmissionWave, OwnApplication } from "@edutren/api-client";
import { session } from "#lib";
import { goto } from "$app/navigation";
import AdmissionForm from "../../../../lib/modules/education/AdmissionForm.svelte";
import FormFeeCard from "../../../../lib/modules/education/FormFeeCard.svelte";
import { dateId } from "../../../../lib/shared/core/format";
import Icon from "../../../../lib/shared/ui/Icon.svelte";

const STEPS = [
	{ status: "SUBMITTED", label: "Formulir terkirim", next: "Panitia akan memeriksa data Anda." },
	{ status: "VERIFIED", label: "Data diperiksa", next: "Tunggu kabar tahap berikutnya dari panitia." },
	{ status: "TESTED", label: "Tes selesai", next: "Tunggu pengumuman hasil dari panitia." },
	{ status: "ACCEPTED", label: "Diterima", next: "Ikuti petunjuk daftar ulang dari panitia." },
];

const applicant = $derived(
	session.activeContext?.role_code === "PPDB_APPLICANT",
);

let application = $state<OwnApplication | null>(null);
let waves = $state<AdmissionWave[]>([]);
let loading = $state(true);
let editing = $state(false);
let error = $state<string | null>(null);

const reached = $derived(
	application?.status === "ENROLLED"
		? STEPS.length - 1
		: STEPS.findIndex((step) => step.status === application?.status),
);

async function load() {
	loading = true;
	error = null;
	try {
		const institution = session.activeContext?.institution_id;
		application = await session.client.ownApplication();
		// Only needed while the form can still change.
		if (institution && (!application || application.status === "SUBMITTED"))
			waves = (await session.client.openAdmission(institution)).waves;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat pendaftaran.";
	} finally {
		loading = false;
	}
}

$effect(() => {
	if (session.hydrated && applicant) void load();
});

function saved(sent: OwnApplication) {
	application = sent;
	editing = false;
}

async function logout() {
	await session.logout();
	await goto("/", { replaceState: true });
}
</script>

<svelte:head>
	<title>Status pendaftaran</title>
</svelte:head>

<section class="mx-auto max-w-2xl px-4 py-10">
	{#if !session.hydrated || (applicant && loading)}
		<p class="text-sm text-slate-600" role="status">Memuat pendaftaran…</p>
	{:else if !applicant}
		<h1 class="text-2xl font-semibold tracking-tight text-slate-900">Status pendaftaran</h1>
		<div class="mt-6 flex gap-3 rounded-xl border border-emerald-200 bg-emerald-50 p-5 text-emerald-900" role="status">
			<Icon name="check-circle" size={22} class="shrink-0" />
			<div>
				<h2 class="font-semibold">Akun ini bukan lagi akun pendaftar</h2>
				<p class="mt-1 text-sm">Pendaftaran sudah selesai diproses.</p>
				<a href="/" class="mt-2 inline-block text-sm font-medium underline">Buka beranda akun</a>
			</div>
		</div>
	{:else if error}
		<h1 class="text-2xl font-semibold tracking-tight text-slate-900">Status pendaftaran</h1>
		<div class="mt-6 rounded-xl border border-red-200 bg-red-50 p-5 text-sm text-red-900" role="alert">
			<p>{error}</p>
			<button type="button" class="mt-3 min-h-11 rounded-md border border-red-300 bg-white px-4 text-sm font-medium" onclick={() => void load()}>
				Coba lagi
			</button>
		</div>
	{:else if !application || editing}
		<h1 class="text-2xl font-semibold tracking-tight text-slate-900">
			{application ? "Perbaiki formulir" : "Isi formulir pendaftaran"}
		</h1>
		<p class="mt-1 text-sm text-slate-600">
			Untuk {session.userName ?? "calon peserta didik"} ke {session.activeContext?.workspace_name ?? "lembaga ini"}.
		</p>
		<div class="mt-6">
			{#if waves.length > 0 || application}
				<AdmissionForm {waves} {application} onSaved={saved} />
			{:else}
				<p class="rounded-xl border border-amber-200 bg-amber-50 p-5 text-sm text-amber-900" role="status">
					Belum ada gelombang pendaftaran yang dibuka. Akun Anda sudah aktif; masuk lagi saat pendaftaran dibuka.
				</p>
			{/if}
		</div>
		{#if application}
			<button type="button" class="mt-3 min-h-11 px-2 text-sm font-medium text-teal-800 hover:underline" onclick={() => (editing = false)}>
				Batal
			</button>
		{/if}
	{:else}
		<h1 class="text-2xl font-semibold tracking-tight text-slate-900">Status pendaftaran</h1>
		<p class="mt-1 text-sm text-slate-600">
			Nomor pendaftaran <strong class="font-mono text-slate-900">{application.registration_number}</strong>
		</p>
		{#if application.status === "REJECTED"}
			<div class="mt-6 rounded-xl border border-red-200 bg-red-50 p-5 text-red-900" role="status">
				<h2 class="font-semibold">Belum diterima</h2>
				<p class="mt-1 text-sm">Hubungi panitia bila ada pertanyaan tentang hasil ini.</p>
			</div>
		{:else}
			<ol class="mt-6 rounded-xl border border-slate-200 bg-white p-5" aria-label="Tahap pendaftaran">
				{#each STEPS as step, index (step.status)}
					{@const done = index <= reached}
					<li class="flex gap-3 pb-5 last:pb-0" aria-current={index === reached ? "step" : undefined}>
						<span class="grid size-7 shrink-0 place-items-center rounded-full text-xs font-semibold {done ? 'bg-teal-700 text-white' : 'border border-slate-300 text-slate-600'}">
							{#if done}<Icon name="check" size={14} />{:else}{index + 1}{/if}
						</span>
						<div class="text-sm">
							<p class="font-medium {done ? 'text-slate-900' : 'text-slate-600'}">{step.label}</p>
							{#if index === reached}<p class="mt-0.5 text-slate-600">{step.next}</p>{/if}
						</div>
					</li>
				{/each}
			</ol>
		{/if}
		{#if application.form_fee_minor > 0 && application.status !== "REJECTED"}
			<FormFeeCard {application} onSaved={saved} />
		{/if}
		<dl class="mt-4 grid gap-4 rounded-xl border border-slate-200 bg-white p-5 text-sm sm:grid-cols-2">
			{#each [
				["Nama", application.full_name],
				["Lembaga tujuan", session.activeContext?.workspace_name],
				["Gelombang", application.wave_name],
				["Tahun ajaran masuk", application.academic_year],
				["Tanggal lahir", dateId(application.birth_date)],
				["Asal sekolah", application.origin_school],
				["Orang tua atau wali", application.guardian_name],
				["Nomor HP", application.guardian_phone],
				["Dikirim", dateId(application.created_at)],
			] as [label, value] (label)}
				<div>
					<dt class="text-slate-500">{label}</dt>
					<dd class="mt-0.5 text-slate-900">{value || "Belum diisi"}</dd>
				</div>
			{/each}
		</dl>
		{#if application.status === "SUBMITTED"}
			<button type="button" class="mt-4 min-h-11 rounded-md border border-slate-300 bg-white px-4 text-sm font-medium text-slate-800 hover:bg-slate-50" onclick={() => (editing = true)}>
				Perbaiki data
			</button>
		{/if}
	{/if}
	{#if session.hydrated}
		<button
			type="button"
			class="mt-6 inline-flex min-h-11 items-center gap-1.5 rounded-md border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-800 hover:bg-slate-50"
			onclick={logout}
		>
			<Icon name="logout" size={16} /> Keluar
		</button>
	{/if}
</section>
