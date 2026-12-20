<script lang="ts">
// Gerbang modul: subtree `/modules/<kode>` (beranda, layar, detail) hanya dirender
// bila modul aktif pada ruang kerja ini (lihat `ModuleGate.svelte`).
import { page } from "$app/state";
import ModuleGate from "../../../lib/app/ModuleGate.svelte";

const { children } = $props();
const code = $derived(page.params.code ?? "");
</script>

<ModuleGate {code}>
	{@render children()}
</ModuleGate>
