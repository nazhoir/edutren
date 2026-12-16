<script lang="ts">
	// Beranda modul: daftar layar per submenu. Rincian data ada di `/modules/<kode>/<tampilan>`.
	import { page } from "$app/state";
	import ModuleHome from "../../../lib/app/ModuleHome.svelte";

	const code = $derived(page.params.code ?? "");
</script>

<ModuleHome {code} />
