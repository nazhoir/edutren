<script lang="ts">
// Portal list for own/children's data (grades, worship, KHS, exams, payslips).
// The `/api/v1/portal/*` endpoints already limit rows by the token, not by parameters.

import { EdutrenApiError } from "@edutren/api-client";
import { ErrorState, LoadingState } from "@edutren/ui";
import { session } from "#lib";
import type { Row } from "../../shared/core/index";
import { searchClass } from "../../shared/ui/form/control";
import {
	Banner,
	Button,
	EmptyState,
	Icon,
	PageHeader,
} from "../../shared/ui/index";
import AddRowDialog from "../data/AddRowDialog.svelte";
import { signalApiError } from "../shell/moduleSignals";
import { type PortalOpen, portalFields, portalOpeners, portalRequest } from "./portalTables";
import { STAFF_HOME } from "../shell/routes";
import { isNotLinked } from "./accountLink";
import { homeCrumb, managesWorkspace } from "../shell/sessionNav";
import TypedCell from "../data/TypedCell.svelte";

const {
	endpoint,
	title,
	description,
	home,
}: { endpoint: string; title: string; description?: string; home: string } =
	$props();

type Page = { data?: Row[]; meta?: { next_cursor?: string | null } };

const PAGE = 50;
let rows = $state<Row[]>([]);
let nextCursor = $state<string | null>(null);
let loading = $state(true);
let loadingMore = $state(false);
let error = $state<string | null>(null);
/** The account belongs to nobody in the records yet: something to ask for, not a failure. */
let unlinked = $state<string | null>(null);
let search = $state("");
let requesting = $state(false);
let notice = $state<string | null>(null);
let loadSeq = 0;

/** `/staff` sits below the user's own home; the other portals are a home themselves. */
const trail = $derived(
	home === STAFF_HOME
		? [homeCrumb(), { label: "Kepegawaian saya", href: home }]
		: [{ label: "Beranda", href: home }],
);
const fields = $derived(portalFields(endpoint, home));
const request = $derived(portalRequest(endpoint, home));
const openers = $derived(
	portalOpeners(endpoint, home, session.enabledModules),
);
const openable = $derived(rows.some((row) => openers.some((o) => o.shown(row))));
/** A link for what has its own page, a dialog for the rest. */
const openWith = (row: Row, opener: PortalOpen) =>
	opener.href
		? { href: opener.href(row, home) }
		: { onclick: () => void (opened = { row, opener }) };
let opened = $state.raw<{ row: Row; opener: PortalOpen } | null>(null);
/** The only possible value of `request.single`, e.g. a guardian's one child. */
let only = $state<string | null>(null);
let opening = $state(false);
/** Why the form cannot be opened yet. */
let blocked = $state<string | null>(null);
const noun = $derived(title.toLowerCase().replace(/ saya$/, ""));
const filtered = $derived.by(() => {
	const q = search.trim().toLowerCase();
	if (!q) return rows;
	return rows.filter((row) =>
		fields.some((field) =>
			String(row[field.name] ?? "")
				.toLowerCase()
				.includes(q),
		),
	);
});

async function readPage(cursor: string | null): Promise<Page> {
	return session.client.apiList<Page>(
		endpoint,
		`limit=${PAGE}${cursor ? `&cursor=${cursor}` : ""}`,
	);
}

async function load() {
	const seq = ++loadSeq;
	loading = true;
	error = null;
	unlinked = null;
	try {
		const body = await readPage(null);
		if (seq !== loadSeq) return;
		rows = Array.isArray(body.data) ? body.data : [];
		nextCursor = body.meta?.next_cursor ?? null;
	} catch (e) {
		if (seq !== loadSeq) return;
		rows = [];
		nextCursor = null;
		if (e instanceof EdutrenApiError) signalApiError(e.body.code);
		if (e instanceof EdutrenApiError && isNotLinked(e.body.code)) {
			unlinked = e.message;
			return;
		}
		error = e instanceof Error ? e.message : "Gagal memuat data.";
	} finally {
		if (seq === loadSeq) loading = false;
	}
}

async function loadMore() {
	if (!nextCursor || loadingMore) return;
	const seq = loadSeq;
	loadingMore = true;
	try {
		const body = await readPage(nextCursor);
		if (seq !== loadSeq) return;
		rows = [...rows, ...(body.data ?? [])];
		nextCursor = body.meta?.next_cursor ?? null;
	} catch (e) {
		if (seq === loadSeq)
			error = e instanceof Error ? e.message : "Gagal memuat data.";
	} finally {
		loadingMore = false;
	}
}

/** Open the form, unless the school has nothing to pick from yet. */
async function openRequest() {
	if (!request) return;
	const { missing, single, form } = request;
	notice = null;
	blocked = null;
	only = null;
	opening = true;
	try {
		const lists = form.fields.filter(
			({ name, endpoint }) => endpoint && (name === single || missing[name]),
		);
		const rows = await Promise.all(
			lists.map(async ({ endpoint }) => {
				const body = await session.client.apiList<Page>(endpoint as string, "");
				return body.data ?? [];
			}),
		);
		for (const [i, { name }] of lists.entries()) {
			if (rows[i].length === 0 && missing[name]) {
				blocked = missing[name];
				return;
			}
			if (name === single && rows[i].length === 1) only = String(rows[i][0].id);
		}
	} catch {
		// The form shows the same lists and says what went wrong.
	} finally {
		opening = false;
	}
	requesting = true;
}

/** Portal accounts send to the portal route; staff use the module's own route. */
function sender(target: string | undefined) {
	return target
		? (body: Record<string, unknown>) =>
				session.client.apiWrite(target, {
					method: "POST",
					body: JSON.stringify(body),
				})
		: undefined;
}

$effect(() => {
	void endpoint;
	search = "";
	notice = null;
	requesting = false;
	opened = null;
	void load();
});
</script>

<svelte:head>
	<title>{title} · Edutren</title>
</svelte:head>

<div class="space-y-5">
	<PageHeader {title} description={description ?? "Data milik akun Anda pada ruang kerja aktif."} crumbs={[...trail, { label: title }]}>
		{#snippet actions()}
			{#if request}
				<Button variant="primary" icon="plus" loading={opening} onclick={() => void openRequest()}>{request.button}</Button>
			{/if}
		{/snippet}
	</PageHeader>

	{#if blocked}
		<Banner tone="info">{blocked}</Banner>
	{/if}
	{#if notice}
		<Banner tone="success">{notice}</Banner>
	{/if}

	{#if unlinked}
		<EmptyState icon="link" title="Akun belum terhubung ke data Anda" description={unlinked}>
			{#if managesWorkspace()}<Button variant="primary" href={`/users/${session.userId}`}>Hubungkan akun saya</Button>{/if}
			<Button onclick={() => void load()}>Periksa lagi</Button>
		</EmptyState>
	{:else if error}
		<ErrorState message={error} onRetry={load} />
	{:else if loading}
		<LoadingState label="Memuat data…" />
	{:else if rows.length === 0}
		<EmptyState title={`Belum ada ${noun}`} description={request ? `Tekan "${request.button}" untuk mengirim yang pertama.` : "Data akan tampil di sini setelah tersedia pada lembaga aktif."} />
	{:else}
		<div class="flex flex-wrap items-center justify-between gap-3">
			<div class="relative w-full sm:w-72">
				<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-500" />
				<input
					type="search"
					aria-label={`Cari ${noun}`}
					bind:value={search}
					placeholder={`Cari ${noun}…`}
					class={searchClass}
				/>
			</div>
			<p class="text-sm text-slate-600" aria-live="polite">
				{search.trim() ? `${filtered.length} dari ${rows.length}` : rows.length} data{nextCursor ? " dimuat" : ""}
			</p>
		</div>

		{#if filtered.length === 0}
			<EmptyState title="Tidak ada yang cocok" description={`Tidak ada data yang memuat "${search.trim()}"${nextCursor ? " pada data yang sudah dimuat" : ""}.`} />
		{:else}
			<!-- Phones read one record at a time; a seven-column table would scroll sideways. -->
			<ul class="space-y-3 md:hidden">
				{#each filtered as row, index (row.id ?? index)}
					<li class="rounded-lg border border-slate-200 bg-white p-4">
						<dl class="space-y-1.5 text-sm">
							{#each fields as field (field.name)}
								<div class="flex justify-between gap-4">
									<dt class="shrink-0 text-slate-600">{field.label}</dt>
									<dd class="min-w-0 text-right break-words text-slate-900"><TypedCell {field} {row} /></dd>
								</div>
							{/each}
						</dl>
						{#if openers.some((o) => o.shown(row))}
							<div class="mt-3 flex flex-wrap gap-2">
								{#each openers.filter((o) => o.shown(row)) as opener (opener.label)}
									<Button variant={opener.primary ? "primary" : "secondary"} icon={opener.icon} {...openWith(row, opener)}>{opener.label}</Button>
								{/each}
							</div>
						{/if}
					</li>
				{/each}
			</ul>
			<div class="hidden overflow-x-auto rounded-lg border border-slate-200 bg-white md:block">
				<table class="min-w-full divide-y divide-slate-200 text-sm">
					<thead class="bg-slate-50 text-left text-xs font-semibold text-slate-600">
						<tr>
							{#each fields as field (field.name)}
								<th class="px-4 py-3">{field.label}</th>
							{/each}
							{#if openable}<th class="px-4 py-3 text-right">Aksi</th>{/if}
						</tr>
					</thead>
					<tbody class="divide-y divide-slate-100">
						{#each filtered as row, index (row.id ?? index)}
							<tr class="hover:bg-slate-50/70">
								{#each fields as field (field.name)}
									<td class="px-4 py-2.5 text-slate-800"><TypedCell {field} {row} /></td>
								{/each}
								{#if openable}
									<td class="px-4 py-1.5 text-right whitespace-nowrap">
										{#each openers.filter((o) => o.shown(row)) as opener (opener.label)}
											<Button size="sm" variant={opener.primary ? "secondary" : "ghost"} icon={opener.icon} {...openWith(row, opener)}>{opener.label}</Button>
										{/each}
									</td>
								{/if}
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
		{#if nextCursor}
			<div class="flex justify-center">
				<Button loading={loadingMore} onclick={() => void loadMore()}>Muat lagi</Button>
			</div>
		{/if}
	{/if}
</div>

{#if requesting && request}
	<AddRowDialog
		form={{
			...request.form,
			fields: request.form.fields.filter((field) => !only || field.name !== request.single),
			endpoint: request.endpoint ?? endpoint,
			send: sender(request.endpoint),
		}}
		label={request.title}
		title={request.title}
		submitLabel="Kirim"
		saved={request.saved}
		fixed={only && request.single ? { ...request.fixed, [request.single]: only } : request.fixed}
		onSaved={(message) => {
			requesting = false;
			notice = message;
			void load();
		}}
		onClose={() => (requesting = false)}
	/>
{/if}

{#if opened?.opener.dialog}
	{@const loadDialog = opened.opener.dialog}
	{@const { row } = opened}
	{#await loadDialog() then { default: Panel }}
		<Panel
			{row}
			base={endpoint}
			onClose={() => (opened = null)}
			onDone={(message) => {
				opened = null;
				notice = message;
				void load();
			}}
		/>
	{/await}
{/if}
