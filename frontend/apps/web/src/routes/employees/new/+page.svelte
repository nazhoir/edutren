<script lang="ts">
// K-66 Stage 4 (H-03): step-by-step add employee form.
//
// The steps follow 00 REFERENCE/01-Alur Tambah GTK: NIK check (pull the person profile
// when already registered), biodata, staffing & placement, education history,
// then review and save through `POST /api/v1/employees` (the CreateRequest contract).
// The generic form still exists for other modules; employees use this page because
// BR-HR-01 requires two education levels and a five-attribute classification.
import { onMount } from "svelte";
import { goto } from "$app/navigation";
import { session } from "#lib";
import { today } from "../../../lib/app/actionFields";
import FunctionalRoleSelect from "../../../lib/app/data/FunctionalRoleSelect.svelte";
import {
	FUNCTIONAL_POSITION_HINT,
	functionalRoleLabel,
} from "../../../lib/shared/core/functionalRoles";
import { enumLabel } from "../../../lib/shared/core/labels";
import Banner from "../../../lib/shared/ui/Banner.svelte";
import Button from "../../../lib/shared/ui/Button.svelte";
import PageHeader from "../../../lib/shared/ui/PageHeader.svelte";
import {
	controlClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../../lib/shared/ui/form/control";

type PersonLookup = {
	id: string;
	nik: string;
	full_name: string;
	birth_place: string | null;
	birth_date: string | null;
	gender: string | null;
};

type EmployeeRef = { id: string; nik: string; full_name: string };
type InstitutionRef = { id: string; label: string };
type CreatedEmployee = { id: string; full_name: string };

type EducationRow = {
	level: string;
	school_name: string;
	year_in: string;
	year_out: string;
	diploma_number: string;
	diploma_key: string;
	file_name: string;
};

const MARITAL = [
	{ value: "BELUM KAWIN", label: "Belum kawin" },
	{ value: "KAWIN", label: "Kawin" },
	{ value: "CERAI HIDUP", label: "Cerai hidup" },
	{ value: "CERAI MATI", label: "Cerai mati" },
];
const EDUCATION_LEVELS = [
	"SD/MI",
	"SMP/MTs",
	"SMA/SMK/MA",
	"D3",
	"S1",
	"S2",
	"S3",
];
const EMPLOYEE_CLASSES = [
	{ value: "YAYASAN", label: "Yayasan" },
	{ value: "SATUAN_PENDIDIKAN", label: "Satuan pendidikan" },
	{ value: "PERGURUAN_TINGGI", label: "Perguruan tinggi" },
	{ value: "LAINNYA", label: "Lainnya" },
];
const EMPLOYMENT_STATUSES = [
	"GTY",
	"PTY",
	"GTT",
	"PTT",
	"DPK",
	"DIPERKERJAKAN",
	"PNS",
	"PPPK",
	"HONORER",
	"KONTRAK",
	"MAGANG",
	"LAINNYA",
];
const SATMINKAL_TYPES = [
	{ value: "INSTITUTION", label: "Lembaga" },
	{ value: "EXTERNAL", label: "Instansi eksternal" },
];
const STEPS = [
	{ title: "Cek NIK", hint: "Tarikan profil orang bila NIK sudah terdaftar." },
	{ title: "Biodata", hint: "Identitas pribadi dan kontak." },
	{ title: "Kepegawaian", hint: "Klasifikasi dan penempatan." },
	{ title: "Pendidikan", hint: "Minimal dua jenjang; ijazah SLTA ke atas wajib." },
	{ title: "Tinjau", hint: "Periksa sebelum menyimpan." },
];

const canWrite = $derived(
	session.featureAccess("employees", undefined, "edit") !== false &&
		(session.isSuperadmin || session.permissions.includes("HR_WRITE")),
);

let step = $state(0);
let busy = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let fieldErrors = $state<Record<string, string>>({});

let nikChecked = $state("");
let person = $state<PersonLookup | null>(null);
let existingEmployee = $state<EmployeeRef | null>(null);
/** Institutions to choose from; only the Foundation workspace has a choice. */
let institutions = $state<InstitutionRef[]>([]);
const ownInstitution = $derived(
	session.activeContext?.scope_type === "INSTITUTION"
		? session.activeContext
		: null,
);

let form = $state({
	nik: "",
	full_name: "",
	birth_place: "",
	birth_date: "",
	gender: "",
	marital_status: "",
	spouse_name: "",
	gtk_type: "",
	employee_class: "",
	employment_status: "",
	functional_role: "",
	functional_position: "",
	position: "",
	nip: "",
	nuptk: "",
	nidn: "",
	nidk: "",
	nup: "",
	satminkal_id: "",
	satminkal_type: "INSTITUTION",
	satminkal_name: "",
	started_on: today(),
	appointed_on: today(),
	phone: "",
	email: "",
});

let educations = $state<EducationRow[]>([blankEducation(), blankEducation()]);

function blankEducation(): EducationRow {
	return {
		level: "",
		school_name: "",
		year_in: "",
		year_out: "",
		diploma_number: "",
		diploma_key: "",
		file_name: "",
	};
}

function messageOf(err: unknown): string {
	return err instanceof Error ? err.message : "Permintaan gagal.";
}

async function apiData<T>(path: string): Promise<T> {
	return session.client.api<T>(`/api/v1${path}`);
}

async function apiSend<T>(
	path: string,
	method: string,
	payload?: unknown,
): Promise<T> {
	const res = await session.client.apiWrite<T>(`/api/v1${path}`, {
		method,
		body: payload === undefined ? undefined : JSON.stringify(payload),
	});
	return res.data;
}

function serverFieldErrors(err: unknown): Record<string, string> {
	const body = (err as { body?: { field_errors?: { field: string; issue: string }[] } })
		?.body;
	const out: Record<string, string> = {};
	for (const item of body?.field_errors ?? []) out[item.field] = item.issue;
	return out;
}

onMount(() => {
	if (!ownInstitution) void loadInstitutions();
});

async function loadInstitutions() {
	try {
		institutions = await apiData<InstitutionRef[]>("/refs/institutions?limit=100");
	} catch (err) {
		error = `Daftar lembaga gagal dimuat: ${messageOf(err)}`;
	}
}

/** The home unit by name; only an outside employer is typed. */
const satminkalName = $derived(
	form.satminkal_type === "EXTERNAL"
		? form.satminkal_name.trim()
		: ownInstitution
			? ownInstitution.workspace_name
			: (institutions.find((row) => row.id === form.satminkal_id)?.label ?? ""),
);

// ----------------------------------------------------------------- Step 1 --
async function checkNik() {
	error = null;
	notice = null;
	fieldErrors = {};
	const nik = form.nik.trim();
	if (!/^\d{16}$/.test(nik)) {
		fieldErrors = { nik: "NIK harus 16 digit angka." };
		return;
	}
	busy = true;
	try {
		person = await apiData<PersonLookup | null>(
			`/persons/lookup-nik?nik=${encodeURIComponent(nik)}`,
		);
		const rows = await apiData<EmployeeRef[]>(
			`/employees?limit=5&q=${encodeURIComponent(nik)}`,
		);
		existingEmployee = rows.find((row) => row.nik === nik) ?? null;
		nikChecked = nik;
		if (person) {
			form.full_name ||= person.full_name ?? "";
			form.birth_place ||= person.birth_place ?? "";
			form.birth_date ||= person.birth_date ?? "";
			form.gender ||= person.gender ?? "";
			notice = `NIK terdaftar sebagai orang: ${person.full_name}. Biodata terisi otomatis; periksa kembali.`;
		} else if (existingEmployee) {
			notice = "NIK sudah menjadi pegawai di ruang kerja ini.";
		} else {
			notice = "NIK belum terdaftar; lengkapi biodata baru pada langkah berikut.";
		}
		if (existingEmployee) {
			error = `NIK sudah dipakai pegawai ${existingEmployee.full_name}. Buka detail pegawai untuk menambah penugasan.`;
		}
	} catch (err) {
		error = messageOf(err);
	} finally {
		busy = false;
	}
}

// ------------------------------------------------------- Per-step validation --
function validNik(): boolean {
	if (!/^\d{16}$/.test(form.nik.trim())) {
		fieldErrors = { nik: "NIK harus 16 digit angka." };
		return false;
	}
	return true;
}

function validBiodata(): boolean {
	const errors: Record<string, string> = {};
	if (!form.full_name.trim()) errors.full_name = "Nama lengkap wajib diisi.";
	if (!form.birth_place.trim()) errors.birth_place = "Tempat lahir wajib diisi.";
	if (!form.birth_date) errors.birth_date = "Tanggal lahir wajib diisi.";
	if (!["L", "P"].includes(form.gender)) {
		errors.gender = "Pilih jenis kelamin.";
	}
	if (!form.marital_status) errors.marital_status = "Status perkawinan wajib dipilih.";
	if (form.marital_status === "KAWIN" && !form.spouse_name.trim()) {
		errors.spouse_name = "Nama pasangan wajib diisi jika status Kawin.";
	}
	fieldErrors = errors;
	return Object.keys(errors).length === 0;
}

function validKepegawaian(): boolean {
	const errors: Record<string, string> = {};
	if (!["GURU", "TENDIK"].includes(form.gtk_type)) {
		errors.gtk_type = "Jenis GTK wajib dipilih (Guru atau Tenaga kependidikan).";
	}
	if (form.satminkal_type === "EXTERNAL" && !form.satminkal_name.trim()) {
		errors.satminkal_name = "Nama instansi wajib diisi untuk Satminkal eksternal.";
	}
	fieldErrors = errors;
	return Object.keys(errors).length === 0;
}

function validEducations(): boolean {
	const errors: Record<string, string> = {};
	const rows = filledEducations();
	if (rows.length < 2) {
		errors.educations = "Minimal 2 riwayat pendidikan wajib diisi.";
	} else {
		if (!rows.some((row) => row.level === "SD/MI")) {
			errors.educations = "Wajib memiliki riwayat pendidikan SD/MI.";
		}
		if (!rows.some((row) => ["SMA/SMK/MA", "D3", "S1", "S2", "S3"].includes(row.level))) {
			errors.educations =
				"Wajib memiliki pendidikan terakhir SLTA/sederajat ke atas.";
		}
	}
	rows.forEach((row) => {
		// Blank rows are skipped on save, so point at the row as it stands on the screen.
		const index = educations.indexOf(row);
		if (!row.level) errors[`educations[${index}].level`] = "Jenjang wajib dipilih.";
		if (!row.school_name.trim()) {
			errors[`educations[${index}].school_name`] =
				"Nama sekolah/lembaga/perguruan tinggi wajib diisi.";
		}
		if (!row.year_out) {
			errors[`educations[${index}].year_out`] = "Tahun lulus wajib diisi.";
		}
		const advanced = ["SMA/SMK/MA", "D3", "S1", "S2", "S3"].includes(row.level);
		if (advanced && !row.diploma_number.trim()) {
			errors[`educations[${index}].diploma_number`] =
				"Nomor ijazah wajib diisi untuk jenjang SLTA ke atas.";
		}
		if (advanced && !row.diploma_key) {
			errors[`educations[${index}].diploma_key`] =
				"Scan ijazah wajib diunggah untuk jenjang SLTA ke atas.";
		}
		if (["D3", "S1", "S2", "S3"].includes(row.level) && !row.year_in) {
			errors[`educations[${index}].year_in`] =
				"Tahun masuk wajib diisi untuk jenjang perguruan tinggi.";
		}
	});
	fieldErrors = errors;
	return Object.keys(errors).length === 0;
}

function filledEducations(): EducationRow[] {
	return educations.filter((row) =>
		[
			row.level,
			row.school_name,
			row.year_in,
			row.year_out,
			row.diploma_number,
			row.diploma_key,
		].some((value) => String(value ?? "").trim() !== ""),
	);
}

function next() {
	error = null;
	notice = null;
	if (step === 0 && !validNik()) return;
	if (step === 0 && existingEmployee) {
		error = `NIK sudah dipakai pegawai ${existingEmployee.full_name}.`;
		return;
	}
	if (step === 1 && !validBiodata()) return;
	if (step === 2 && !validKepegawaian()) return;
	if (step === 3 && !validEducations()) return;
	step = Math.min(STEPS.length - 1, step + 1);
}

function back() {
	error = null;
	fieldErrors = {};
	step = Math.max(0, step - 1);
}

// --------------------------------------------------------------- Education --
function addEducation() {
	educations = [...educations, blankEducation()];
}

function removeEducation(index: number) {
	educations = educations.filter((_, position) => position !== index);
}

async function onDiplomaFile(index: number, event: Event) {
	const input = event.currentTarget as HTMLInputElement;
	const file = input.files?.[0];
	if (!file) return;
	if (file.size > 2 * 1024 * 1024) {
		error = "Berkas ijazah maksimum 2 MB.";
		input.value = "";
		return;
	}
	const dataUrl = await new Promise<string>((resolve, reject) => {
		const reader = new FileReader();
		reader.onload = () => resolve(String(reader.result ?? ""));
		reader.onerror = () =>
			reject(reader.error ?? new Error("Berkas gagal dibaca."));
		reader.readAsDataURL(file);
	});
	const rows = [...educations];
	rows[index] = { ...rows[index], diploma_key: dataUrl, file_name: file.name };
	educations = rows;
}

function clearDiploma(index: number) {
	const rows = [...educations];
	rows[index] = { ...rows[index], diploma_key: "", file_name: "" };
	educations = rows;
}

// ------------------------------------------------------------------- Save --
function payload(): Record<string, unknown> {
	const clean = (value: string) => {
		const trimmed = value.trim();
		return trimmed === "" ? null : trimmed;
	};
	const rows = filledEducations().map((row) => ({
		level: row.level,
		school_name: clean(row.school_name),
		year_in: row.year_in ? Number(row.year_in) : null,
		year_out: row.year_out ? Number(row.year_out) : null,
		diploma_number: clean(row.diploma_number),
		diploma_key: clean(row.diploma_key),
	}));
	return {
		nik: form.nik.trim(),
		full_name: form.full_name.trim(),
		birth_place: form.birth_place.trim(),
		birth_date: form.birth_date,
		gender: form.gender,
		marital_status: form.marital_status,
		spouse_name: clean(form.spouse_name),
		gtk_type: form.gtk_type,
		employee_class: clean(form.employee_class),
		employment_status: clean(form.employment_status),
		functional_role: clean(form.functional_role),
		functional_position: clean(form.functional_position),
		position: clean(form.position),
		nip: clean(form.nip),
		nuptk: clean(form.nuptk),
		nidn: clean(form.nidn),
		nidk: clean(form.nidk),
		nup: clean(form.nup),
		...satminkal(),
		started_on: clean(form.started_on),
		appointed_on: clean(form.appointed_on),
		phone: clean(form.phone),
		email: clean(form.email),
		educations: rows,
	};
}

/** The server fills an institution's own name and id; only the exceptions are sent. */
function satminkal(): Record<string, unknown> {
	if (form.satminkal_type === "EXTERNAL")
		return {
			satminkal_type: "EXTERNAL",
			satminkal_name: form.satminkal_name.trim(),
		};
	return form.satminkal_id && !ownInstitution
		? { satminkal_type: "INSTITUTION", satminkal_id: form.satminkal_id }
		: {};
}

async function save() {
	if (!canWrite) return;
	error = null;
	notice = null;
	fieldErrors = {};
	if (!validNik() || !validBiodata() || !validKepegawaian() || !validEducations()) {
		error = "Lengkapi bagian yang ditandai sebelum menyimpan.";
		return;
	}
	busy = true;
	try {
		const created = await apiSend<CreatedEmployee>("/employees", "POST", payload());
		notice = `Pegawai ${created.full_name} ditambahkan.`;
		await goto(`/employees/${encodeURIComponent(created.id)}`);
	} catch (err) {
		const errors = serverFieldErrors(err);
		if (Object.keys(errors).length > 0) fieldErrors = errors;
		error = messageOf(err);
	} finally {
		busy = false;
	}
}

const reviewRows = $derived([
	["NIK", form.nik],
	["Nama lengkap", form.full_name],
	["Tempat / tanggal lahir", [form.birth_place, form.birth_date].filter(Boolean).join(", ")],
	["Jenis kelamin", form.gender === "P" ? "Perempuan" : form.gender === "L" ? "Laki-laki" : "—"],
	["Status perkawinan", form.marital_status || "—"],
	["Jenis GTK", enumLabel(form.gtk_type)],
	["Jenis pegawai", enumLabel(form.employee_class)],
	["Status kepegawaian", enumLabel(form.employment_status)],
	["Peran fungsional", functionalRoleLabel(form.functional_role)],
	["Jabatan fungsional", form.functional_position || "—"],
	["Satminkal", satminkalName || "—"],
	["Mulai bekerja", form.started_on || "—"],
	["Tanggal penetapan", form.appointed_on || "—"],
	["Telepon / e-mail", [form.phone, form.email].filter(Boolean).join(" · ") || "—"],
]);
</script>

<PageHeader
	title="Tambah pegawai"
	description="Form bertahap: cek NIK, biodata, kepegawaian & penempatan, riwayat pendidikan, lalu tinjau."
	crumbs={[
		{ label: "Pegawai (GTK)", href: "/modules/employees/employees" },
		{ label: "Tambah pegawai" },
	]}
>
	{#snippet actions()}
		<Button href="/modules/employees/employees" variant="secondary" icon="arrow-left">
			Kembali
		</Button>
	{/snippet}
</PageHeader>

{#if !canWrite}
	<Banner tone="warning" title="Tidak berwenang menambah pegawai">
		Halaman ini memerlukan izin <code>HR_WRITE</code> (peran SDM atau admin).
	</Banner>
{:else}
	<ol class="mb-4 flex flex-wrap gap-2 text-sm" aria-label="Langkah formulir">
		{#each STEPS as item, index}
			<li
				class="flex items-center gap-2 rounded-full border px-3 py-1"
				class:border-teal-700={index === step}
				class:bg-teal-50={index === step}
				class:border-slate-200={index !== step}
				class:text-slate-600={index !== step}
			>
				<span class="grid size-5 place-items-center rounded-full bg-slate-100 text-xs font-semibold">
					{index + 1}
				</span>
				{item.title}
			</li>
		{/each}
	</ol>

	<div class="grid gap-4">
		{#if error}
			<Banner tone="danger" title="Tidak dapat disimpan">{error}</Banner>
		{/if}
		{#if notice}
			<Banner tone="info" title="Informasi">{notice}</Banner>
		{/if}

		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<div class="mb-3">
				<h2 class="text-base font-semibold text-slate-900">
					Langkah {step + 1}: {STEPS[step].title}
				</h2>
				<p class="text-sm text-slate-500">{STEPS[step].hint}</p>
			</div>

			{#if step === 0}
				<div class="grid max-w-xl gap-3">
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>NIK</span>
						<input
							class="{controlClass} font-mono"
							inputmode="numeric"
							maxlength="16"
							placeholder="16 digit sesuai KTP"
							bind:value={form.nik}
							oninput={() => {
								nikChecked = "";
								person = null;
								existingEmployee = null;
							}}
						/>
					</label>
					{#if fieldErrors.nik}
						<p class="text-sm text-rose-700">{fieldErrors.nik}</p>
					{/if}
					<div class="flex flex-wrap gap-2">
						<Button variant="secondary" icon="search" disabled={busy} onclick={() => void checkNik()}>
							Periksa NIK
						</Button>
						{#if existingEmployee}
							<Button href={`/employees/${existingEmployee.id}`} variant="secondary" icon="arrow-right">
								Buka detail pegawai
							</Button>
						{/if}
					</div>
					{#if nikChecked && person}
						<dl class="grid gap-1 rounded-md bg-slate-50 p-3 text-sm">
							<dt class="text-slate-500">Profil orang</dt>
							<dd class="font-medium text-slate-800">{person.full_name}</dd>
							<dt class="text-slate-500">Lahir</dt>
							<dd>{person.birth_place ?? "—"}, {person.birth_date ?? "—"}</dd>
						</dl>
					{/if}
					{#if nikChecked && !person && !existingEmployee}
						<p class="text-sm text-slate-600">
							NIK belum terdaftar sebagai orang; isi biodata baru di langkah berikut.
						</p>
					{/if}
					<p class="text-xs text-slate-500">
						Pemeriksaan memakai data orang lintas unit dalam ruang kerja ini; bila NIK
						sudah terdaftar, nama dan biodata ditarik agar tidak diketik ulang.
					</p>
				</div>
			{:else if step === 1}
				<div class="grid gap-3 sm:grid-cols-2">
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Nama lengkap *</span>
						<input class={controlClass} bind:value={form.full_name} />
						{#if fieldErrors.full_name}<span class="text-sm text-rose-700">{fieldErrors.full_name}</span>{/if}
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Tempat lahir *</span>
						<input class={controlClass} bind:value={form.birth_place} />
						{#if fieldErrors.birth_place}<span class="text-sm text-rose-700">{fieldErrors.birth_place}</span>{/if}
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Tanggal lahir *</span>
						<input type="date" class={controlClass} bind:value={form.birth_date} />
						{#if fieldErrors.birth_date}<span class="text-sm text-rose-700">{fieldErrors.birth_date}</span>{/if}
					</label>
					<fieldset class="text-sm">
						<legend class={fieldLabelTextClass}>Jenis kelamin *</legend>
						<div class="flex gap-4 py-2">
							<label class="flex items-center gap-2">
								<input type="radio" name="gender" value="L" bind:group={form.gender} />
								Laki-laki
							</label>
							<label class="flex items-center gap-2">
								<input type="radio" name="gender" value="P" bind:group={form.gender} />
								Perempuan
							</label>
						</div>
						{#if fieldErrors.gender}<span class="text-sm text-rose-700">{fieldErrors.gender}</span>{/if}
					</fieldset>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Status perkawinan *</span>
						<select class={controlClass} bind:value={form.marital_status}>
							<option value="">— Pilih status —</option>
							{#each MARITAL as option}
								<option value={option.value}>{option.label}</option>
							{/each}
						</select>
						{#if fieldErrors.marital_status}<span class="text-sm text-rose-700">{fieldErrors.marital_status}</span>{/if}
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Nama pasangan</span>
						<input class={controlClass} bind:value={form.spouse_name} />
						{#if fieldErrors.spouse_name}<span class="text-sm text-rose-700">{fieldErrors.spouse_name}</span>{/if}
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Telepon</span>
						<input class={controlClass} inputmode="tel" bind:value={form.phone} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>E-mail</span>
						<input type="email" class={controlClass} bind:value={form.email} />
					</label>
				</div>
			{:else if step === 2}
				<div class="grid gap-3 sm:grid-cols-2">
					<fieldset class="text-sm">
						<legend class={fieldLabelTextClass}>Jenis GTK *</legend>
						<div class="flex gap-4 py-2">
							<label class="flex items-center gap-2">
								<input type="radio" name="gtk_type" value="GURU" bind:group={form.gtk_type} />
								Guru
							</label>
							<label class="flex items-center gap-2">
								<input type="radio" name="gtk_type" value="TENDIK" bind:group={form.gtk_type} />
								Tenaga kependidikan
							</label>
						</div>
						{#if fieldErrors.gtk_type}<span class="text-sm text-rose-700">{fieldErrors.gtk_type}</span>{/if}
					</fieldset>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jenis pegawai</span>
						<select class={controlClass} bind:value={form.employee_class}>
							<option value="">— Belum ditetapkan —</option>
							{#each EMPLOYEE_CLASSES as option}
								<option value={option.value}>{option.label}</option>
							{/each}
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Status kepegawaian</span>
						<select class={controlClass} bind:value={form.employment_status}>
							<option value="">— Belum ditetapkan —</option>
							{#each EMPLOYMENT_STATUSES as status}
								<option value={status}>{enumLabel(status)}</option>
							{/each}
						</select>
					</label>
					<FunctionalRoleSelect bind:value={form.functional_role} gtkType={form.gtk_type} />
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jabatan fungsional</span>
						<input class={controlClass} bind:value={form.functional_position} />
						<span class="text-xs font-normal text-slate-500">{FUNCTIONAL_POSITION_HINT}</span>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jabatan / tugas (data lama)</span>
						<input class={controlClass} bind:value={form.position} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>NIP</span>
						<input class={controlClass} bind:value={form.nip} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>NUPTK</span>
						<input class={controlClass} bind:value={form.nuptk} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>NIDN</span>
						<input class={controlClass} bind:value={form.nidn} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>NIDK</span>
						<input class={controlClass} bind:value={form.nidk} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>NUP</span>
						<input class={controlClass} bind:value={form.nup} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jenis Satminkal</span>
						<select class={controlClass} bind:value={form.satminkal_type}>
							{#each SATMINKAL_TYPES as option}
								<option value={option.value}>{option.label}</option>
							{/each}
						</select>
					</label>
					{#if form.satminkal_type === "EXTERNAL"}
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Nama instansi Satminkal *</span>
							<input class={controlClass} maxlength="200" placeholder="Mis. SMP Negeri 1 Contoh" bind:value={form.satminkal_name} />
							{#if fieldErrors.satminkal_name}<span class="text-sm text-rose-700">{fieldErrors.satminkal_name}</span>{/if}
						</label>
					{:else if ownInstitution}
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Satminkal</span>
							<input class={controlClass} value={ownInstitution.workspace_name} disabled />
							<span class="text-xs font-normal text-slate-500">Terisi otomatis dari lembaga aktif.</span>
						</label>
					{:else}
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Satminkal</span>
							<select class={controlClass} bind:value={form.satminkal_id}>
								<option value="">— Belum ditetapkan —</option>
								{#each institutions as row (row.id)}
									<option value={row.id}>{row.label}</option>
								{/each}
							</select>
						</label>
					{/if}
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Mulai bekerja (TMT)</span>
						<input type="date" class={controlClass} bind:value={form.started_on} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Tanggal penetapan</span>
						<input type="date" class={controlClass} bind:value={form.appointed_on} />
					</label>
				</div>
				<p class="mt-3 text-xs text-slate-500">
					Kategori tenaga kerja mengikuti Jenis GTK. Status hidup awal mengikuti
					mode tata kelola; SK dan penugasan dicatat dari halaman detail.
				</p>
			{:else if step === 3}
				{#if fieldErrors.educations}
					<p class="mb-2 text-sm text-rose-700">{fieldErrors.educations}</p>
				{/if}
				<div class="grid gap-3">
					{#each educations as row, index}
						<div class="grid gap-2 rounded-md border border-slate-200 p-3 sm:grid-cols-2 lg:grid-cols-3">
							<label class={fieldLabelClass}>
								<span class={fieldLabelTextClass}>Jenjang *</span>
								<select class={controlClass} bind:value={row.level}>
									<option value="">— Pilih —</option>
									{#each EDUCATION_LEVELS as level}
										<option value={level}>{level}</option>
									{/each}
								</select>
								{#if fieldErrors[`educations[${index}].level`]}
									<span class="text-sm text-rose-700">{fieldErrors[`educations[${index}].level`]}</span>
								{/if}
							</label>
							<label class={fieldLabelClass}>
								<span class={fieldLabelTextClass}>Nama sekolah/lembaga/PT *</span>
								<input class={controlClass} maxlength="200" bind:value={row.school_name} />
								{#if fieldErrors[`educations[${index}].school_name`]}
									<span class="text-sm text-rose-700">{fieldErrors[`educations[${index}].school_name`]}</span>
								{/if}
							</label>
							<label class={fieldLabelClass}>
								<span class={fieldLabelTextClass}>Tahun masuk</span>
								<input class={controlClass} type="number" min="1900" max="2100" bind:value={row.year_in} />
								{#if fieldErrors[`educations[${index}].year_in`]}
									<span class="text-sm text-rose-700">{fieldErrors[`educations[${index}].year_in`]}</span>
								{/if}
							</label>
							<label class={fieldLabelClass}>
								<span class={fieldLabelTextClass}>Tahun lulus *</span>
								<input class={controlClass} type="number" min="1900" max="2100" bind:value={row.year_out} />
								{#if fieldErrors[`educations[${index}].year_out`]}
									<span class="text-sm text-rose-700">{fieldErrors[`educations[${index}].year_out`]}</span>
								{/if}
							</label>
							<label class={fieldLabelClass}>
								<span class={fieldLabelTextClass}>Nomor ijazah</span>
								<input class={controlClass} bind:value={row.diploma_number} />
								{#if fieldErrors[`educations[${index}].diploma_number`]}
									<span class="text-sm text-rose-700">{fieldErrors[`educations[${index}].diploma_number`]}</span>
								{/if}
							</label>
							<div class={fieldLabelClass}>
								<span class={fieldLabelTextClass}>Scan ijazah</span>
								{#if row.diploma_key}
									<div class="flex flex-wrap items-center gap-2 py-1 text-sm">
										<span class="truncate">{row.file_name || "Berkas terunggah"}</span>
										<Button variant="secondary" onclick={() => clearDiploma(index)}>Hapus</Button>
									</div>
								{:else}
									<input
										class={controlClass}
										type="file"
										aria-label={`Scan ijazah baris ${index + 1}`}
										accept="image/*,application/pdf"
										onchange={(event) => void onDiplomaFile(index, event)}
									/>
								{/if}
								{#if fieldErrors[`educations[${index}].diploma_key`]}
									<span class="text-sm text-rose-700">{fieldErrors[`educations[${index}].diploma_key`]}</span>
								{/if}
							</div>
							<div class="sm:col-span-2 lg:col-span-3">
								<Button
									variant="secondary"
									icon="trash"
									disabled={educations.length <= 2}
									onclick={() => removeEducation(index)}
								>
									Hapus baris
								</Button>
							</div>
						</div>
					{/each}
					<div>
						<Button variant="secondary" icon="plus" onclick={addEducation}>
							Tambah jenjang
						</Button>
					</div>
				</div>
				<p class="mt-3 text-xs text-slate-500">
					Pendidikan terakhir diambil dari jenjang tertinggi di sini. Minimal dua
					riwayat (SD/MI dan SLTA ke atas). Nomor dan scan ijazah
					wajib untuk SLTA ke atas; tahun masuk wajib untuk D3/S1/S2/S3. Berkas maksimum
					2 MB.
				</p>
			{:else}
				<div class="grid gap-4">
					<div class="overflow-x-auto rounded-md border border-slate-200">
						<table class="min-w-full text-sm">
							<tbody>
								{#each reviewRows as [label, value]}
									<tr class="border-b border-slate-100 last:border-0">
										<th class="w-56 px-3 py-2 text-left font-medium text-slate-500">{label}</th>
										<td class="px-3 py-2 text-slate-800">{value || "—"}</td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
					<div>
						<p class="mb-2 text-sm font-medium text-slate-800">Riwayat pendidikan</p>
						<ul class="grid gap-1 text-sm">
							{#each filledEducations() as row}
								<li>
									{row.level} · {row.school_name}, lulus {row.year_out || "—"}
									{row.diploma_number ? ` · ijazah ${row.diploma_number}` : ""}
									{row.diploma_key ? " · berkas terunggah" : ""}
								</li>
							{/each}
						</ul>
					</div>
					<p class="text-xs text-slate-500">
						Setelah disimpan, pegawai masuk direktori dengan status awal sesuai mode tata
						kelola (mis. Menunggu SK pada lembaga terkelola). SK dan penugasan dicatat
						dari halaman detail pegawai.
					</p>
				</div>
			{/if}

			<div class="mt-4 flex flex-wrap gap-2 border-t border-slate-100 pt-3">
				<Button variant="secondary" icon="arrow-left" disabled={step === 0 || busy} onclick={back}>
					Sebelumnya
				</Button>
				{#if step < STEPS.length - 1}
					<Button variant="primary" icon="arrow-right" disabled={busy} onclick={next}>
						Lanjut
					</Button>
				{:else}
					<Button variant="primary" icon="check" disabled={busy} onclick={() => void save()}>
						Simpan pegawai
					</Button>
				{/if}
			</div>
		</section>
	</div>
{/if}
