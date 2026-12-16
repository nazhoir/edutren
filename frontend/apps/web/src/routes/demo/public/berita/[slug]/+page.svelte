<script lang="ts">
	import { page } from "$app/state";
	import Page from "../../../../../lib/demo/pages/publik/Post.svelte";
</script>

{#key page.params.slug}<Page slug={page.params.slug ?? ""} />{/key}
