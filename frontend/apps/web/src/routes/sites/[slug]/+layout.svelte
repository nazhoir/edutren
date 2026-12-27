<script lang="ts">
import PublicShell from "../../../lib/app/shell/PublicShell.svelte";
import { EMPTY_HOST_SITE } from "../../../lib/public";

const { data, children } = $props();
</script>

<PublicShell
	site={{ ...EMPTY_HOST_SITE, workspace_name: data.site.name }}
	home="/sites/{data.site.slug}"
>
	{@render children()}
</PublicShell>
