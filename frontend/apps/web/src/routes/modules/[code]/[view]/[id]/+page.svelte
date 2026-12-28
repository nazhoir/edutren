<script lang="ts">
// Detail of one row: `/modules/<code>/<view>/<id>`.
import { page } from "$app/state";
import RecordDetail from "../../../../../lib/app/data/RecordDetail.svelte";
import { resolveViewKey } from "../../../../../lib/app/viewSlugs";

const code = $derived(page.params.code ?? "");
const view = $derived(resolveViewKey(code, page.params.view ?? ""));
const id = $derived(page.params.id ?? "");
</script>

<RecordDetail {code} viewKey={view} {id} />
