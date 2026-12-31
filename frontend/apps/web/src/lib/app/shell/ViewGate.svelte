<script lang="ts">
// Screen gate: a screen the menu does not offer to this role also says so when its address is
// opened directly, instead of showing a table the server refuses to fill.
import type { Snippet } from "svelte";
import { session } from "#lib";
import { viewOf } from "../../modules/registry";
import { Button, EmptyState } from "../../shared/ui/index";
import { managersOnly } from "../adapter";
import { liveViewLabel } from "./liveNav";
import { homeCrumb } from "./sessionNav";
import { resolveViewKey } from "../viewSlugs";
import { holds, readsRows } from "../data/writeAccess";

const {
	code,
	view: slug,
	children,
}: { code: string; view: string; children: Snippet } = $props();

const view = $derived(viewOf(code, resolveViewKey(code, slug)));
const allowed = $derived(
	!view ||
		(holds(session, view.read) &&
			(Boolean(view.custom) ||
				!managersOnly(view.table, view.module) ||
				session.isSuperadmin ||
				session.permissions.length === 0 ||
				readsRows(session.permissions, view.table))),
);
const label = $derived(
	view
		? liveViewLabel(view, session.activeContext?.institution_category)
		: "ini",
);
</script>

{#if allowed}
	{@render children()}
{:else}
	<div class="mx-auto max-w-2xl px-4 py-16">
		<EmptyState
			icon="lock"
			title="Layar ini bukan untuk peran Anda"
			description={`${label} dibuka oleh petugas yang mengurusnya. Bila Anda memang bertugas di sini, minta admin lembaga menyesuaikan peran Anda.`}
		>
			<Button variant="primary" href={homeCrumb().href}>Kembali ke beranda</Button>
		</EmptyState>
	</div>
{/if}
