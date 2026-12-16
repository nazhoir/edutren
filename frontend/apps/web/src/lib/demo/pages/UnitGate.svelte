<script lang="ts">
	// Penjaga halaman modul: modul/layar yang tidak berlaku di jenis lembaga aktif menampilkan
	// penjelasan + tombol pindah ke lembaga yang memakainya (bukan halaman kosong atau 404). Modul di luar
	// daftar menu peran (mis. Kasir Toko membuka Tagihan lewat URL) ditolak dengan penjelasan tugas peran.
	import type { InstitutionCategory } from "@postren/i18n-terms";
	import type { Snippet } from "svelte";
	import { roleByCode } from "../core/permissions";
	import { unitName } from "../data/units";
	import { moduleByCode, unitsUsing } from "../modules/registry";
	import { demo } from "../state/demo.svelte";
	import Button from "../ui/Button.svelte";
	import EmptyState from "../ui/EmptyState.svelte";

	interface Props {
		units?: InstitutionCategory[];
		what: string;
		/** Kode modul untuk pemeriksaan daftar menu peran admin. */
		module?: string;
		children: Snippet;
	}

	const { units, what, module, children }: Props = $props();
	const role = $derived(roleByCode(demo.adminRole));
	const roleBlocked = $derived(!!module && !!role.modules && !role.modules.includes(module));
	const allowed = $derived(!units || demo.activeUnitId === "all" || units.includes(demo.institution));
	const targets = $derived(unitsUsing(units));

	function go(id: string) {
		demo.unitId = id;
		demo.persist();
	}
</script>

{#if roleBlocked}
	<EmptyState icon="lock" title="{what} di luar tugas {role.label}" description="Peran ini hanya membuka: {(role.modules ?? []).map((m) => moduleByCode(m)?.label ?? m).join(', ')}. Minta Admin Lembaga menambah peran bila perlu akses.">
		<Button variant="primary" href="/demo/admin">Kembali ke beranda</Button>
	</EmptyState>
{:else if allowed}
	{@render children()}
{:else}
	<EmptyState icon="building" title="{what} tidak dipakai di {unitName(demo.activeUnitId)}" description="Fitur ini berlaku untuk {targets.map((u) => u.short).join(', ')}. Pindah lembaga untuk membukanya; data setiap lembaga terpisah.">
		{#each targets as u (u.id)}<Button variant="primary" onclick={() => go(u.id)}>Buka di {u.short}</Button>{/each}
	</EmptyState>
{/if}
