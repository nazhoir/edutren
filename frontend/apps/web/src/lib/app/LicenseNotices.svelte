<script lang="ts">
// Pemberitahuan lisensi untuk admin di kerangka staf: lisensi dicabut/kedaluwarsa,
// aplikasi terkunci, laporan ke Edutren tertunda, pembaruan, kuota, dan mode
// pengembangan. Data dari `GET /license-status`; galat jaringan tidak ditampilkan.
// Saat lisensi dicabut, kedaluwarsa, atau terkunci, admin dapat menempelkan token
// baru dari dashboard Edutren (`POST /license-status/token`).

import { EdutrenApiError, type LicenseStatus } from "@edutren/api-client";
import { session } from "#lib";
import { Banner, Button } from "../shared/ui/index";
import { controlMonoClass } from "../shared/ui/form/control";
import { type LicenseNotice, licenseNotices } from "./license";
import { licenseErrorText, licenseTokenProblem } from "./setup";

let status = $state<LicenseStatus | null>(null);
// Pemberitahuan info dapat ditutup untuk sesi ini; bahaya dan peringatan tetap tampil.
let dismissed = $state<string[]>([]);
let newToken = $state("");
let saving = $state(false);
let formError = $state<string | null>(null);
let saved = $state(false);

const notices = $derived(
	licenseNotices(status).filter(
		(notice) => notice.tone !== "info" || !dismissed.includes(notice.title),
	),
);
const needsToken = $derived(notices.some((notice) => notice.tone === "danger"));

function canSee(): boolean {
	const role = session.activeContext?.role_code ?? "";
	return session.isSuperadmin || role.includes("ADMIN");
}

async function load() {
	if (!session.authenticated || !canSee()) {
		status = null;
		return;
	}
	try {
		status = await session.client.licenseStatus();
	} catch {
		// Luring atau tanpa akses: jangan menampilkan apa pun.
		status = null;
	}
}

function dismiss(notice: LicenseNotice) {
	dismissed = [...dismissed, notice.title];
}

async function replaceToken(event: SubmitEvent) {
	event.preventDefault();
	formError = licenseTokenProblem(newToken, status?.enforced === true);
	if (formError) return;
	saving = true;
	try {
		status = await session.client.replaceLicenseToken(newToken.trim());
		newToken = "";
		saved = true;
	} catch (error) {
		formError =
			error instanceof EdutrenApiError
				? licenseErrorText(error.body.code, error.body.message)
				: "Token belum dapat disimpan. Periksa koneksi lalu coba lagi.";
	} finally {
		saving = false;
	}
}

$effect(() => {
	void session.activeContext?.id;
	void load();
});
</script>

{#if notices.length || saved}
	<div class="mb-4 space-y-2" aria-label="Status lisensi">
		{#if saved && !needsToken}
			<Banner tone="success" title="Token lisensi diperbarui" onDismiss={() => (saved = false)}>
				Lisensi aktif kembali. Perubahan data dapat dilakukan seperti biasa.
			</Banner>
		{/if}
		{#each notices as notice (notice.title)}
			<Banner
				tone={notice.tone}
				title={notice.title}
				onDismiss={notice.tone === "info" ? () => dismiss(notice) : undefined}
			>
				{notice.body}
			</Banner>
		{/each}
		{#if needsToken}
			<form
				class="rounded-lg border border-slate-200 bg-white p-3"
				onsubmit={replaceToken}
				aria-label="Ganti token lisensi"
			>
				<label for="license-new-token" class="block text-sm font-medium text-slate-800">
					Tempel token baru dari dashboard Edutren
				</label>
				<div class="mt-2 flex flex-col gap-2 sm:flex-row">
					<input
						id="license-new-token"
						type="text"
						bind:value={newToken}
						required
						autocomplete="off"
						spellcheck="false"
						placeholder="v4.public.…"
						class="{controlMonoClass} min-w-0 flex-1"
					/>
					<Button type="submit" variant="primary" loading={saving}>Simpan token</Button>
				</div>
				{#if formError}
					<p class="mt-2 text-sm text-rose-700" role="alert">{formError}</p>
				{/if}
			</form>
		{/if}
	</div>
{/if}
