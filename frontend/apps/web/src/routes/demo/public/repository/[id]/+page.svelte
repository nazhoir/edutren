<script lang="ts">
	import { page } from "$app/state";
	import Page from "../../../../../lib/demo/pages/publik/RepositoryItem.svelte";
</script>

{#key page.params.id}<Page id={page.params.id ?? ""} />{/key}
