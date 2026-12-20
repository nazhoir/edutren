<script lang="ts">
// Pemberitahuan lisensi untuk admin di kerangka staf: lisensi dicabut/kedaluwarsa,
// aplikasi terkunci, laporan ke Edutren tertunda, pembaruan, kuota, dan mode
// pengembangan. Data dari `GET /license-status`; galat jaringan tidak ditampilkan.

import type { LicenseStatus } from "@edutren/api-client";
import { session } from "#lib";
import { Banner } from "../shared/ui/index";
import { type LicenseNotice, licenseNotices } from "./license";

let status = $state<LicenseStatus | null>(null);
// Pemberitahuan info dapat ditutup untuk sesi ini; bahaya dan peringatan tetap tampil.
let dismissed = $state<string[]>([]);

const notices = $derived(
	licenseNotices(status).filter(
		(notice) => notice.tone !== "info" || !dismissed.includes(notice.title),
	),
);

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

$effect(() => {
	void session.activeContext?.id;
	void load();
});
</script>

{#if notices.length}
	<div class="mb-4 space-y-2" aria-label="Status lisensi">
		{#each notices as notice (notice.title)}
			<Banner
				tone={notice.tone}
				title={notice.title}
				onDismiss={notice.tone === "info" ? () => dismiss(notice) : undefined}
			>
				{notice.body}
			</Banner>
		{/each}
	</div>
{/if}
