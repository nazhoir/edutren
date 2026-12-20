<script lang="ts">
// Tautan submenu modul di sidebar (`/modules/<kode>/<tampilan>`) — memilih tab tampilan yang sama
// seperti yang dipakai halaman induk `/modules/<kode>`.
import { page } from "$app/state";
import DynamicModuleView from "../../../../lib/app/DynamicModuleView.svelte";
import { resolveViewKey } from "../../../../lib/app/viewSlugs";

const code = $derived(page.params.code ?? "");
const view = $derived(resolveViewKey(code, page.params.view ?? ""));
</script>

<DynamicModuleView {code} viewKey={view} />
