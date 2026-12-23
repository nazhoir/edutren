<script lang="ts">
// Module gate: content is only rendered when (one of) the modules is active in this
// workspace. API routes already reject with `MODULE_NOT_ENABLED`; without this gate
// a disabled module's page would still open through a direct URL and look
// usable. Used by `/modules/<code>`, portal screens, and cross-module pages.
import type { Snippet } from "svelte";
import { session } from "#lib";
import { moduleByCode } from "../shared/modules/index";
import { Banner, Button, EmptyState } from "../shared/ui/index";

interface Props {
	/** Module code; a list means any one active is enough. */
	code: string | readonly string[];
	children: Snippet;
	/** Student/guardian/teacher portal: no catalog link (not their authority). */
	portal?: boolean;
}

const { code, children, portal = false }: Props = $props();
const codes = $derived(typeof code === "string" ? [code] : [...code]);
const enabled = $derived(
	codes.length === 0 || codes.some((c) => session.enabledModules.includes(c)),
);
// The name from the registry ("Perpustakaan"), not the raw code (`library`).
const names = $derived(
	codes.map((c) => moduleByCode(c)?.label ?? c).join(" / "),
);
const canOpenCatalog = $derived(
	!portal && (session.isSuperadmin || session.permissions.includes("MANAGE")),
);
// Foundation admins supervise: confidential modules stay closed, the rest is view-and-decide.
const closed = $derived(
	!portal &&
		codes.length > 0 &&
		codes.every((c) => session.featureAccess(c, undefined, "view") === false),
);
const viewOnly = $derived(!portal && codes.some((c) => session.viewOnly(c)));
const setsBasicData = $derived(
	codes.includes("academic") &&
		session.mayWriteTable("academic", "edu_subjects"),
);
</script>

{#if enabled && closed}
	<div class="mx-auto max-w-2xl px-4 py-16">
		<EmptyState
			icon="lock"
			title="Tidak dibuka untuk admin yayasan"
			description={`Catatan ${names} bersifat rahasia dan hanya dapat dibuka petugas lembaga.`}
		/>
	</div>
{:else if enabled}
	{#if viewOnly && setsBasicData}
		<div class="mb-4">
			<Banner tone="info" title="Data dasar akademik diisi yayasan">
				Tahun ajaran, semester, tingkat, peminatan, kurikulum, dan kalender yang Anda isi di sini dipakai semua lembaga. Mata pelajaran tampil di lembaga yang Anda pilih di Katalog mapel. Rombel, jadwal, dan nilai diisi petugas lembaga.
			</Banner>
		</div>
	{:else if viewOnly}
		<div class="mb-4">
			<Banner tone="info" title="Mode lihat dan setujui">
				Sebagai admin yayasan, Anda dapat melihat data {names} dan memutuskan pengajuan. Pengisian data dilakukan petugas, misalnya Admin Lembaga, Bendahara, atau SDM.
			</Banner>
		</div>
	{/if}
	{@render children()}
{:else if !session.hydrated}
	<p class="py-16 text-center text-sm text-slate-500">Memeriksa modul…</p>
{:else if portal}
	<div class="mx-auto max-w-2xl px-4 py-16">
		<EmptyState
			icon="box"
			title="Layanan belum tersedia"
			description={`Layanan ${names} belum diaktifkan oleh lembaga Anda. Hubungi admin lembaga bila Anda membutuhkannya.`}
		/>
	</div>
{:else}
	<div class="mx-auto max-w-2xl px-4 py-16">
		<EmptyState
			icon="box"
			title="Modul belum aktif"
			description={canOpenCatalog
				? `Modul ${names} belum diaktifkan pada ruang kerja ini, jadi menunya belum muncul dan datanya tidak dibuka. Aktifkan lebih dulu di katalog modul.`
				: `Modul ${names} belum diaktifkan pada ruang kerja ini. Minta admin lembaga mengaktifkannya di katalog modul.`}
		>
			{#if canOpenCatalog}
				<Button href="/apps" icon="box">Buka katalog modul</Button>
			{/if}
		</EmptyState>
	</div>
{/if}
