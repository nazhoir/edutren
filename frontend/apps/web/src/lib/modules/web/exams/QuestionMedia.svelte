<script lang="ts">
// Picture or sound of a question. The link works for a few minutes, so it is asked for again when
// it no longer opens.
import { session } from "#lib";
import { Button } from "../../../shared/ui/index";

interface Link {
	url: string;
	mime_type: string;
}

const {
	sessionId,
	questionId,
	number,
	links,
}: {
	sessionId: string;
	questionId: string;
	number: number;
	/** Links already opened in this room, by question. */
	links: Map<string, Link>;
} = $props();

let link = $state<Link | null>(null);
let failed = $state(false);
let retried = false;

async function load() {
	failed = false;
	const id = questionId;
	const known = links.get(id);
	if (known) {
		link = known;
		return;
	}
	try {
		const reply = await session.client.apiWrite<Link>(
			`/portal/cbt/sessions/${sessionId}/questions/${id}/media`,
			{ method: "POST", body: "{}" },
		);
		links.set(id, reply.data);
		if (id === questionId) link = reply.data;
	} catch {
		if (id === questionId) failed = true;
	}
}

function broken() {
	links.delete(questionId);
	link = null;
	if (retried) {
		failed = true;
		return;
	}
	retried = true;
	void load();
}

$effect(() => {
	void questionId;
	link = null;
	retried = false;
	void load();
});
</script>

{#if failed}
	<div class="flex flex-wrap items-center gap-3 rounded-md border border-amber-300 bg-amber-50 p-3 text-sm text-amber-900" role="alert">
		<span class="flex-1">Berkas soal ini belum bisa dibuka.</span>
		<Button onclick={() => { retried = false; void load(); }}>Muat lagi</Button>
	</div>
{:else if !link}
	<div class="grid h-40 place-items-center rounded-md bg-slate-100 text-sm text-slate-600" role="status">Memuat berkas soal…</div>
{:else if link.mime_type.startsWith("audio/")}
	<audio class="w-full" controls preload="metadata" src={link.url} onerror={broken} aria-label="Rekaman soal {number}"></audio>
{:else}
	<img class="max-h-[28rem] w-auto max-w-full rounded-md border border-slate-200 bg-white object-contain" src={link.url} alt="Gambar soal {number}" onerror={broken} />
{/if}
