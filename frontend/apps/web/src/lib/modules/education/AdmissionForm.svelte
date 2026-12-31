<script lang="ts">
// Application form of an applicant account; the name and NIK come from the account.
import type { AdmissionWave, OwnApplication } from "@edutren/api-client";
import { untrack } from "svelte";
import { session } from "#lib";
import { dateId, rupiah } from "../../shared/core/format";

interface Props {
	waves: AdmissionWave[];
	/** Filled in when the applicant corrects a form that was already sent. */
	application?: OwnApplication | null;
	onSaved: (application: OwnApplication) => void;
}

const { waves, application = null, onSaved }: Props = $props();

const form = $state(
	untrack(() => ({
		wave_id: application?.wave_id ?? (waves.length === 1 ? waves[0].id : ""),
		birth_date: application?.birth_date ?? "",
		gender: application?.gender ?? "",
		origin_school: application?.origin_school ?? "",
		guardian_name: application?.guardian_name ?? "",
		guardian_phone: application?.guardian_phone ?? "",
	})),
);
let error = $state<string | null>(null);
let busy = $state(false);

// The wave of a sent form stays a choice after it closed.
const choices = $derived(
	application && !waves.some((wave) => wave.id === application.wave_id)
		? [
				{
					id: application.wave_id,
					name: application.wave_name,
					academic_year: application.academic_year,
					closes_on: "",
					form_fee_minor: 0,
				},
				...waves,
			]
		: waves,
);

function problem(): string | null {
	if (!form.wave_id) return "Pilih gelombang pendaftaran.";
	if (!form.birth_date) return "Tanggal lahir wajib diisi.";
	if (!form.gender) return "Pilih jenis kelamin.";
	if (!form.guardian_name.trim())
		return "Nama orang tua atau wali wajib diisi.";
	if (!/^[+\d][\d\s-]{7,}$/.test(form.guardian_phone.trim()))
		return "Nomor HP orang tua atau wali belum benar.";
	return null;
}

async function send(event: SubmitEvent) {
	event.preventDefault();
	error = problem();
	if (error) return;
	busy = true;
	try {
		onSaved(
			await session.client.sendApplication({
				...form,
				origin_school: form.origin_school.trim() || null,
			}),
		);
	} catch (e) {
		error =
			e instanceof Error ? e.message : "Formulir belum terkirim. Coba lagi.";
	} finally {
		busy = false;
	}
}

const field =
	"mt-1 min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm focus:border-teal-600 focus:outline-2 focus:outline-offset-1 focus:outline-teal-600";
</script>

<form class="space-y-4 rounded-xl border border-slate-200 bg-white p-5" onsubmit={send} novalidate>
	<label class="block text-sm font-medium text-slate-800">
		Gelombang
		<select class={field} bind:value={form.wave_id} required>
			<option value="" disabled>Pilih gelombang</option>
			{#each choices as wave (wave.id)}
				<option value={wave.id}>
					{wave.name}{wave.academic_year ? `, tahun ajaran ${wave.academic_year}` : ""}{wave.closes_on ? `, ditutup ${dateId(wave.closes_on)}` : ""}{wave.form_fee_minor > 0 ? `, biaya formulir ${rupiah(wave.form_fee_minor)}` : ""}
				</option>
			{/each}
		</select>
	</label>
	<label class="block text-sm font-medium text-slate-800">
		Tanggal lahir
		<input class={field} type="date" bind:value={form.birth_date} required />
	</label>
	<fieldset>
		<legend class="text-sm font-medium text-slate-800">Jenis kelamin</legend>
		<div class="mt-1 flex gap-4">
			{#each [["L", "Laki-laki"], ["P", "Perempuan"]] as [value, label] (value)}
				<label class="flex min-h-11 items-center gap-2 text-sm text-slate-800">
					<input type="radio" name="gender" {value} bind:group={form.gender} class="size-4 accent-teal-700" />
					{label}
				</label>
			{/each}
		</div>
	</fieldset>
	<label class="block text-sm font-medium text-slate-800">
		Asal sekolah (opsional)
		<input class={field} bind:value={form.origin_school} maxlength="200" />
	</label>
	<label class="block text-sm font-medium text-slate-800">
		Nama orang tua atau wali
		<input class={field} bind:value={form.guardian_name} maxlength="200" required />
	</label>
	<label class="block text-sm font-medium text-slate-800">
		Nomor HP orang tua atau wali
		<input class={field} type="tel" bind:value={form.guardian_phone} maxlength="30" autocomplete="tel" required />
	</label>
	{#if error}
		<p class="rounded-md bg-red-50 px-3 py-2 text-sm text-red-800" role="alert">{error}</p>
	{/if}
	<button
		type="submit"
		class="min-h-11 w-full rounded-md bg-teal-700 px-4 py-2.5 text-sm font-medium text-white hover:bg-teal-800 disabled:opacity-60"
		disabled={busy}
	>
		{busy ? "Mengirim…" : application ? "Simpan perbaikan" : "Kirim formulir"}
	</button>
</form>
