<script lang="ts">
// Periode rapor milik modul Akademik: halaman (dan pemanggilan API-nya) baru
// dipasang setelah modul terbukti aktif.
import ModuleGate from "../../lib/app/ModuleGate.svelte";

const { children } = $props();
</script>

<ModuleGate code="academic">
	{@render children()}
</ModuleGate>
