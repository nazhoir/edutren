<script lang="ts">
// Import from Excel for any screen listed in `lib/app/import/specs.ts`.
import { page } from "$app/state";
import ImportScreen from "../../../../../lib/app/import/ImportScreen.svelte";
import { resolveViewKey } from "../../../../../lib/app/viewSlugs";
import {
	moduleByCode,
	viewOf,
} from "../../../../../lib/shared/modules/registry";
import { EmptyState } from "../../../../../lib/shared/ui/index";

const code = $derived(page.params.code ?? "");
const requested = $derived(
	viewOf(code, resolveViewKey(code, page.params.view ?? "")),
);
// A board or calendar shows the same table as its plain list, whose form has the full settings.
const view = $derived(
	requested?.custom
		? (moduleByCode(code)?.views.find(
				(v) => v.table === requested.table && !v.custom,
			) ?? requested)
		: requested,
);
</script>

{#if view}
	{#key `${code}/${view.key}`}
		<ImportScreen {code} {view} />
	{/key}
{:else}
	<EmptyState title="Layar tidak ditemukan" description="Buka impor dari tombol Impor Excel di halaman daftar data." />
{/if}
