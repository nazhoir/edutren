<script lang="ts">
// Detail satu baris: `/modules/<kode>/<tampilan>/<id>`.
import { page } from "$app/state";
import RecordDetail from "../../../../../lib/app/RecordDetail.svelte";
import { resolveViewKey } from "../../../../../lib/app/viewSlugs";

const code = $derived(page.params.code ?? "");
const view = $derived(resolveViewKey(code, page.params.view ?? ""));
const id = $derived(page.params.id ?? "");
</script>

<RecordDetail {code} viewKey={view} {id} />
