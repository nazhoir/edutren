<script lang="ts">
	// PPDB daring: gelombang → data calon → orang tua → berkas → tinjau → nomor pendaftaran; cek status.
	import { dateId, rupiah } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import FileInput from "../../ui/form/FileInput.svelte";
	import Icon from "../../ui/Icon.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";

	let tab = $state("daftar");
	let step = $state(1);
	let waveId = $state("");
	let f = $state<Record<string, string>>({ nik: "", full_name: "", birth_date: "2011-05-14", gender: "", origin_school: "", nisn: "", guardian_name: "", guardian_phone: "", guardian_email: "" });
	let files = $state<Record<string, string | null>>({ kk: null, akta: null, rapor: null });
	let agree = $state(false);
	let errors = $state<Record<string, string>>({});
	let done = $state<Row | null>(null);
	let lookup = $state("");
	let found = $state<Row | null | undefined>(undefined);

	const query = createQuery(() => db.all("ppdb_waves"));
	const wave = $derived(waveId ? db.get("ppdb_waves", waveId) : undefined);

	function validate(s: number): boolean {
		const e: Record<string, string> = {};
		if (s === 1 && !waveId) e.wave = "Pilih gelombang yang sedang dibuka.";
		if (s === 2) {
			if (!/^\d{16}$/.test(f.nik ?? "")) e.nik = "NIK harus 16 digit angka (lihat Kartu Keluarga).";
			else if (db.first("ppdb_applications", (a) => a.nik === f.nik && a.wave_id === waveId)) e.nik = "NIK ini sudah terdaftar di gelombang yang sama (NIK_ALREADY_REGISTERED).";
			if (!f.full_name?.trim()) e.full_name = "Nama lengkap wajib diisi sesuai akta.";
			const age = 2027 - Number((f.birth_date ?? "").slice(0, 4));
			if (!f.birth_date) e.birth_date = "Tanggal lahir wajib diisi.";
			else if (age < 14 || age > 17) e.birth_date = "Usia per 1 Juli 2027 harus 14–17 tahun.";
			if (!f.gender) e.gender = "Pilih jenis kelamin.";
			if (!f.origin_school?.trim()) e.origin_school = "Asal sekolah wajib diisi.";
		}
		if (s === 3) {
			if (!f.guardian_name?.trim()) e.guardian_name = "Nama orang tua/wali wajib diisi.";
			if (!/^08\d{8,12}$/.test(f.guardian_phone ?? "")) e.guardian_phone = "Nomor HP 08xxxxxxxxxx (aktif WhatsApp).";
			if (f.guardian_email && !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(f.guardian_email)) e.guardian_email = "Format e-mail tidak valid.";
		}
		if (s === 4) {
			if (!files.kk) e.kk = "Kartu Keluarga wajib diunggah.";
			if (!files.rapor) e.rapor = "Rapor semester terakhir wajib diunggah.";
		}
		if (s === 5 && !agree) e.agree = "Centang pernyataan kebenaran data.";
		errors = e;
		return Object.keys(e).length === 0;
	}

	function next() {
		if (validate(step)) step++;
	}

	async function submit() {
		if (!validate(5)) return;
		const res = await perform(() => db.insert("ppdb_applications", { wave_id: waveId, registration_number: `PPDB27-${String(db.count("ppdb_applications") + 1).padStart(4, "0")}`, nik: f.nik, full_name: f.full_name, birth_date: f.birth_date, gender: f.gender, origin_school: f.origin_school, guardian_name: f.guardian_name, guardian_phone: f.guardian_phone, test_score: null, status: "SUBMITTED", note: null }), { success: "Pendaftaran terkirim." });
		if (res.ok) done = res.value;
	}

	function check() {
		found = db.first("ppdb_applications", (a) => String(a.registration_number).toUpperCase() === lookup.trim().toUpperCase()) ?? null;
	}

	const FLOW = ["SUBMITTED", "VERIFIED", "TESTED", "ACCEPTED", "ENROLLED"];
	const field = (name: string, label: string, opts: { type?: string; placeholder?: string; inputmode?: "numeric" | "tel" | "email" } = {}) => ({ name, label, ...opts });
</script>

<div class="mx-auto max-w-3xl px-4 py-10">
	<h1 class="text-2xl font-semibold">PPDB 2027/2028</h1>
	<p class="mt-1 text-slate-600">Pendaftaran peserta didik baru SMA Al-Hikmah Bandung.</p>
	<div class="mt-5"><Tabs tabs={[{ key: "daftar", label: "Daftar" }, { key: "status", label: "Cek status" }]} active={tab} onChange={(k) => (tab = k)} /></div>

	{#if tab === "status"}
		<section class="rounded-lg border border-slate-200 p-5">
			<label class="block text-sm"><span class="mb-1 block font-medium">Nomor pendaftaran</span><input bind:value={lookup} placeholder="PPDB27-0001" class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono uppercase" onkeydown={(e) => e.key === "Enter" && check()} /></label>
			<div class="mt-3"><Button variant="primary" icon="search" onclick={check} reason={lookup.trim() ? null : "Isi nomor pendaftaran."}>Cek</Button></div>
			{#if found === null}<div class="mt-4"><Banner tone="danger">Nomor pendaftaran tidak ditemukan. Periksa kembali atau hubungi panitia.</Banner></div>{:else if found}
				<div class="mt-5">
					<p class="font-semibold">{found.full_name} <span class="font-mono text-sm text-slate-500">{found.registration_number}</span></p>
					{#if found.status === "REJECTED"}
						<div class="mt-3"><Banner tone="danger" title="Belum diterima">{found.note ?? "Mohon maaf, Anda belum lolos seleksi gelombang ini."} Anda dapat mendaftar di gelombang berikutnya.</Banner></div>
					{:else}
						<ol class="mt-3 space-y-3">{#each FLOW as s, i}{@const idx = FLOW.indexOf(String(found.status))}<li class="flex items-center gap-3"><span class="grid size-7 place-items-center rounded-full text-xs font-semibold {i < idx ? 'bg-emerald-100 text-emerald-800' : i === idx ? 'bg-teal-700 text-white' : 'bg-slate-100 text-slate-400'}">{#if i < idx}<Icon name="check" size={14} />{:else}{i + 1}{/if}</span><span class="text-sm {i === idx ? 'font-semibold' : 'text-slate-600'}">{enumLabel(s)}{#if s === "TESTED" && found.test_score} · nilai {found.test_score}{/if}</span></li>{/each}</ol>
						{#if found.status === "ACCEPTED"}<div class="mt-3"><Banner tone="success" title="Selamat, Anda diterima!">Lakukan daftar ulang paling lambat 7 hari: bawa berkas asli dan bukti bayar.</Banner></div>{/if}
					{/if}
				</div>
			{/if}
		</section>
	{:else if done}
		<section class="rounded-lg border border-emerald-200 bg-emerald-50 p-6 text-center">
			<span class="mx-auto grid size-14 place-items-center rounded-full bg-white text-emerald-700"><Icon name="check-circle" size={30} /></span>
			<p class="mt-3 text-lg font-semibold text-emerald-900">Pendaftaran terkirim</p>
			<p class="font-mono text-2xl font-semibold">{done.registration_number}</p>
			<p class="mt-2 text-sm text-emerald-900">Simpan nomor ini untuk cek status. Biaya formulir {rupiah(wave?.form_fee_minor)} dibayar ke VA 8808 2027 {String(done.registration_number).slice(-4)} paling lambat 2 hari.</p>
			<div class="mt-4 flex justify-center gap-2"><Button icon="printer" onclick={() => window.print()}>Cetak bukti</Button><Button variant="primary" onclick={() => { tab = "status"; lookup = String(done?.registration_number); check(); }}>Cek status</Button></div>
		</section>
	{:else}
		<QueryView {query} skeleton="form">
			{#snippet children(waves)}
				<ol class="mb-5 grid grid-cols-5 gap-1 text-[11px] sm:text-xs" aria-label="Langkah pendaftaran">{#each ["Gelombang", "Calon siswa", "Orang tua", "Berkas", "Kirim"] as l, i}<li class="rounded px-1 py-2 text-center {step === i + 1 ? 'bg-teal-700 font-semibold text-white' : step > i + 1 ? 'bg-teal-50 text-teal-900' : 'bg-slate-100 text-slate-500'}" aria-current={step === i + 1 ? "step" : undefined}>{l}</li>{/each}</ol>
				<section class="rounded-lg border border-slate-200 p-5">
					{#if step === 1}
						<fieldset class="space-y-2"><legend class="mb-2 font-semibold">Pilih gelombang</legend>
							{#each waves as w (w.id)}
								<label class="flex items-start gap-3 rounded-lg border p-3 {w.status !== 'OPEN' ? 'cursor-not-allowed opacity-60' : 'cursor-pointer'} {waveId === w.id ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}">
									<input type="radio" name="wave" class="mt-1 accent-teal-700" disabled={w.status !== "OPEN"} checked={waveId === w.id} onchange={() => (waveId = w.id)} />
									<span class="flex-1"><span class="flex flex-wrap items-center gap-2 font-medium">{w.name}<StatusBadge value={w.status} label={w.status === "OPEN" ? "Dibuka" : w.status === "CLOSED" ? "Ditutup" : "Segera"} /></span><span class="text-sm text-slate-600">{dateId(w.opens_on)} – {dateId(w.closes_on)} · kuota {w.quota} · formulir {Number(w.form_fee_minor) ? rupiah(w.form_fee_minor) : "gratis"}</span></span>
								</label>
							{/each}
						</fieldset>
						{#if errors.wave}<p class="mt-2 text-sm text-rose-700" role="alert">{errors.wave}</p>{/if}
					{:else if step === 2 || step === 3}
						<div class="grid gap-4 sm:grid-cols-2">
							{#each step === 2 ? [field("nik", "NIK calon siswa", { inputmode: "numeric", placeholder: "16 digit" }), field("full_name", "Nama lengkap (sesuai akta)"), field("birth_date", "Tanggal lahir", { type: "date" }), field("nisn", "NISN (opsional)", { inputmode: "numeric" }), field("origin_school", "Asal sekolah")] : [field("guardian_name", "Nama orang tua/wali"), field("guardian_phone", "No. HP (WhatsApp)", { inputmode: "tel", placeholder: "08…" }), field("guardian_email", "E-mail (opsional)", { type: "email", inputmode: "email" })] as fd (fd.name)}
								<label class="block text-sm"><span class="mb-1 block font-medium">{fd.label}</span><input type={fd.type ?? "text"} inputmode={fd.inputmode} placeholder={fd.placeholder} value={f[fd.name]} oninput={(e) => (f = { ...f, [fd.name]: (e.currentTarget as HTMLInputElement).value })} class="min-h-11 w-full rounded-md border px-3 {errors[fd.name] ? 'border-rose-400' : 'border-slate-300'}" aria-invalid={errors[fd.name] ? "true" : undefined} />{#if errors[fd.name]}<span class="mt-1 block text-xs text-rose-700" role="alert">{errors[fd.name]}</span>{/if}</label>
							{/each}
							{#if step === 2}
								<fieldset class="text-sm"><legend class="mb-1 font-medium">Jenis kelamin</legend><div class="flex gap-2">{#each [["L", "Laki-laki"], ["P", "Perempuan"]] as [v, l]}<label class="flex min-h-11 flex-1 items-center justify-center rounded-md border {f.gender === v ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}"><input type="radio" class="sr-only" checked={f.gender === v} onchange={() => (f = { ...f, gender: v })} />{l}</label>{/each}</div>{#if errors.gender}<span class="text-xs text-rose-700">{errors.gender}</span>{/if}</fieldset>
							{/if}
						</div>
					{:else if step === 4}
						<div class="space-y-4">
							{#each [["kk", "Kartu Keluarga *"], ["akta", "Akta kelahiran"], ["rapor", "Rapor semester terakhir *"]] as [k, l]}<div><span class="mb-1 block text-sm font-medium">{l}</span><FileInput id="ppdb-{k}" value={files[k]} onChange={(v) => (files = { ...files, [k]: v })} accept="image/*,application/pdf" invalid={!!errors[k]} />{#if errors[k]}<span class="text-xs text-rose-700">{errors[k]}</span>{/if}</div>{/each}
							<p class="text-xs text-slate-500">JPG/PNG/PDF maks. 5 MB per berkas.</p>
						</div>
					{:else}
						<dl class="grid gap-2 text-sm sm:grid-cols-2">
							<div><dt class="text-xs text-slate-500">Gelombang</dt><dd>{wave?.name}</dd></div>
							<div><dt class="text-xs text-slate-500">Nama</dt><dd>{f.full_name}</dd></div>
							<div><dt class="text-xs text-slate-500">NIK</dt><dd class="font-mono">{f.nik}</dd></div>
							<div><dt class="text-xs text-slate-500">Lahir</dt><dd>{dateId(f.birth_date)}</dd></div>
							<div><dt class="text-xs text-slate-500">Asal sekolah</dt><dd>{f.origin_school}</dd></div>
							<div><dt class="text-xs text-slate-500">Orang tua</dt><dd>{f.guardian_name} · {f.guardian_phone}</dd></div>
						</dl>
						<label class="mt-4 flex items-start gap-2 text-sm"><input type="checkbox" bind:checked={agree} class="mt-0.5 size-4 accent-teal-700" />Saya menyatakan data di atas benar dan bersedia mengikuti seleksi.</label>
						{#if errors.agree}<p class="mt-1 text-xs text-rose-700">{errors.agree}</p>{/if}
					{/if}
					<div class="mt-6 flex justify-between gap-2">
						<Button icon="arrow-left" reason={step === 1 ? "Langkah pertama." : null} onclick={() => step--}>Kembali</Button>
						{#if step < 5}<Button variant="primary" iconRight="arrow-right" onclick={next}>Lanjut</Button>{:else}<Button variant="primary" icon="send" onclick={submit}>Kirim pendaftaran</Button>{/if}
					</div>
				</section>
			{/snippet}
		</QueryView>
	{/if}
</div>
