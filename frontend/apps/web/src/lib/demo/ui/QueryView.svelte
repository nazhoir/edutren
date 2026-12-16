<script lang="ts" generics="T">
	import type { Snippet } from "svelte";
	import type { Query } from "../state/query.svelte";
	import EmptyState from "./EmptyState.svelte";
	import ErrorState from "./ErrorState.svelte";
	import Skeleton from "./Skeleton.svelte";

	interface Props {
		query: Query<T>;
		skeleton?: "table" | "cards" | "detail" | "form" | "list" | "stats";
		emptyTitle?: string;
		emptyDescription?: string;
		emptyIcon?: string;
		empty?: Snippet;
		children: Snippet<[T]>;
		compact?: boolean;
	}

	const { query, skeleton = "table", emptyTitle = "Belum ada data", emptyDescription = "Data akan muncul di sini setelah ditambahkan.", emptyIcon = "inbox", empty, children, compact = false }: Props = $props();
</script>

{#if query.status === "loading"}
	<Skeleton variant={skeleton} rows={compact ? 3 : 6} />
{:else if query.status === "error" && query.error}
	<ErrorState error={query.error} onRetry={() => query.refetch()} {compact} />
{:else if query.status === "empty"}
	{#if empty}{@render empty()}{:else}<EmptyState icon={emptyIcon} title={emptyTitle} description={emptyDescription} {compact} />{/if}
{:else if query.data !== undefined}
	<div class="relative transition-opacity {query.refreshing ? 'opacity-60' : ''}" aria-busy={query.refreshing ? "true" : undefined}>
		{@render children(query.data)}
	</div>
{/if}
