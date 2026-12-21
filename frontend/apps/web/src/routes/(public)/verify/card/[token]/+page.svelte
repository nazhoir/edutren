<script lang="ts">
import { longDate } from "../../../../../lib/print/profile";
import Icon from "../../../../../lib/shared/ui/Icon.svelte";

const { data } = $props();
const card = $derived(data.card);

const verdict = $derived.by(() => {
	if (card.status === "ACTIVE") {
		return {
			tone: "green",
			icon: "shield-check",
			title: "Kartu Aktif & Resmi",
			body: "Identitas keanggotaan ini valid dan tercatat aktif pada penerbit.",
		};
	}
	if (card.status === "EXPIRED") {
		return {
			tone: "amber",
			icon: "alert",
			title: "Kartu Kedaluwarsa",
			body: "Masa berlaku kartu ini telah berakhir. Hubungi penerbit untuk perpanjangan.",
		};
	}
	return {
		tone: "red",
		icon: "x-circle",
		title: "Kartu Dicabut / Tidak Aktif",
		body: "Kartu ini telah dinonaktifkan atau diganti dengan versi terbaru.",
	};
});

const toneClass: Record<string, string> = {
	green: "border-emerald-200 bg-emerald-50 text-emerald-900",
	amber: "border-amber-200 bg-amber-50 text-amber-900",
	red: "border-red-200 bg-red-50 text-red-900",
};

const roleLabel = (role: string) =>
	role === "STUDENT" ? "Siswa / Santri" : role === "EMPLOYEE" ? "Pegawai / Guru" : "Anggota";
</script>

<svelte:head>
	<title>Verifikasi Kartu · {card.holder_name}</title>
	<meta name="robots" content="noindex" />
</svelte:head>

<section class="mx-auto max-w-2xl px-4 py-10">
	<a href="/verify" class="text-sm font-medium text-teal-800 hover:text-teal-900">&larr; Verifikasi lainnya</a>

	<div class="mt-4 flex gap-3 rounded-xl border p-5 {toneClass[verdict.tone]}" role="status">
		<Icon name={verdict.icon} size={24} class="shrink-0" />
		<div>
			<h1 class="text-lg font-semibold">{verdict.title}</h1>
			<p class="mt-1 text-sm">{verdict.body}</p>
		</div>
	</div>

	<div class="mt-6 rounded-xl border border-slate-200 bg-white p-6">
		<div class="flex flex-col items-center gap-5 sm:flex-row sm:items-start">
			{#if card.show_photo_on_verify && card.photo_url}
				<img
					src={card.photo_url}
					alt={card.holder_name}
					class="h-32 w-24 shrink-0 rounded-lg border border-slate-200 object-cover"
				/>
			{/if}
			<dl class="grid w-full flex-1 gap-x-6 gap-y-3 text-sm sm:grid-cols-2">
				<div class="sm:col-span-2">
					<dt class="text-slate-500">Nama pemegang</dt>
					<dd class="mt-0.5 text-base font-semibold text-slate-900">{card.holder_name}</dd>
				</div>
				{#if card.number}
					<div>
						<dt class="text-slate-500">Nomor anggota</dt>
						<dd class="mt-0.5 font-medium text-slate-900">{card.number}</dd>
					</div>
				{/if}
				<div>
					<dt class="text-slate-500">Peran</dt>
					<dd class="mt-0.5 text-slate-900">{roleLabel(card.role)}</dd>
				</div>
				{#if card.unit}
					<div>
						<dt class="text-slate-500">Unit / kelas / jabatan</dt>
						<dd class="mt-0.5 text-slate-900">{card.unit}</dd>
					</div>
				{/if}
				<div>
					<dt class="text-slate-500">Masa berlaku</dt>
					<dd class="mt-0.5 text-slate-900">
						{card.valid_until ? longDate(card.valid_until) : "Selama aktif"}
					</dd>
				</div>
				{#if card.issuer_name}
					<div>
						<dt class="text-slate-500">Penerbit</dt>
						<dd class="mt-0.5 text-slate-900">{card.issuer_name}</dd>
					</div>
				{/if}
				<div>
					<dt class="text-slate-500">Status kartu</dt>
					<dd class="mt-0.5 font-medium text-slate-900">{card.verdict}</dd>
				</div>
				{#if card.card_uid_masked}
					<div>
						<dt class="text-slate-500">Kode kartu</dt>
						<dd class="mt-0.5 font-mono text-xs text-slate-700">{card.card_uid_masked} (v{card.card_version})</dd>
					</div>
				{/if}
			</dl>
		</div>
	</div>
</section>
