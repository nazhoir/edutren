<script lang="ts">
// Digital signature verification & multi-signer panel for `mod_sign_documents`.
// Enforces that only the assigned signer can sign or decline their active step.
import { session } from "#lib";
import { dateTimeShortId } from "../../../shared/core/format";
import type { Row } from "../../../shared/core/index";
import { Banner, Button, Icon, StatusBadge } from "../../../shared/ui/index";
import { controlClass, controlMonoClass } from "../../../shared/ui/form/control";

interface SignerItem {
	id: string;
	document_id: string;
	signer_user_id?: string | null;
	signer_name: string;
	signer_role?: string | null;
	step_order: number;
	status: string;
	signed_at?: string | null;
	note?: string | null;
}

interface RefUser {
	id: string;
	label: string;
	hint?: string | null;
}

const { row }: { code: string; viewKey: string; row: Row } = $props();

let notice = $state<string | null>(null);
let error = $state<string | null>(null);
let signers = $state<SignerItem[]>([]);
let users = $state<RefUser[]>([]);
let loadingSigners = $state(false);
let busy = $state(false);
let selectedUserId = $state("");
let signerName = $state("");
let signerRole = $state("");
let stepOrder = $state(1);

const id = $derived(String(row.id ?? ""));
const currentUserId = $derived(session.userId ?? null);
const meta = $derived(
	(row.document_meta_json && typeof row.document_meta_json === "object"
		? row.document_meta_json
		: {}) as Record<string, unknown>,
);
const qrPlacement = $derived(
	(meta.qr_placement && typeof meta.qr_placement === "object"
		? meta.qr_placement
		: null) as Record<string, unknown> | null,
);
const signatureBlocks = $derived(
	Array.isArray(meta.signature_blocks)
		? (meta.signature_blocks as Record<string, unknown>[])
		: [],
);
const docNote = $derived(typeof meta.note === "string" ? meta.note : "");
const verifyPath = $derived(id ? `/verify/${encodeURIComponent(id)}` : "");
const verifyUrl = $derived(
	String(row.verification_url ?? "") ||
		(typeof window !== "undefined" && verifyPath
			? `${window.location.origin}${verifyPath}`
			: verifyPath),
);
const sha256 = $derived(String(row.sha256_hex ?? "-"));
const hasDeclined = $derived(signers.some((s) => s.status === "DECLINED"));
const minPendingStep = $derived.by(() => {
	const pending = signers.filter((s) => s.status === "PENDING");
	if (!pending.length) return null;
	return Math.min(...pending.map((s) => s.step_order));
});

function canActOn(s: SignerItem): boolean {
	if (s.status !== "PENDING" || hasDeclined) return false;
	if (minPendingStep !== null && s.step_order > minPendingStep) return false;
	if (s.signer_user_id) return s.signer_user_id === currentUserId;
	return session.isSuperadmin || session.permissions.includes("HR_WRITE");
}

function pendingReason(s: SignerItem): string {
	if (hasDeclined) return "Dihentikan karena penolakan";
	if (minPendingStep !== null && s.step_order > minPendingStep) {
		return `Menunggu tahap #${minPendingStep}`;
	}
	return `Menunggu ${s.signer_name}`;
}

async function copyLink() {
	try {
		await navigator.clipboard.writeText(verifyUrl);
		notice = "Tautan verifikasi disalin.";
	} catch {
		notice = `Salin manual: ${verifyUrl}`;
	}
}

async function loadUsers() {
	try {
		const res = await session.client.apiList<{ data?: RefUser[] }>(
			"/refs/users",
			"limit=200",
		);
		users = Array.isArray(res?.data) ? res.data : [];
	} catch {
		users = [];
	}
}

async function loadSigners() {
	if (!id) return;
	loadingSigners = true;
	try {
		const res = await session.client.api<SignerItem[]>(
			`/sign/${encodeURIComponent(id)}/signers`,
		);
		signers = Array.isArray(res) ? res : [];
		stepOrder = signers.length + 1;
	} catch {
		signers = [];
	} finally {
		loadingSigners = false;
	}
}

function onSelectUser(uid: string) {
	selectedUserId = uid;
	const found = users.find((u) => u.id === uid);
	if (found && !signerName.trim()) {
		signerName = found.label;
	}
}

async function addSigner(e: SubmitEvent) {
	e.preventDefault();
	if (!id || !signerName.trim()) return;
	if (!selectedUserId) {
		error = "Pilih akun pengguna penanda tangan agar proses hanya dapat dilakukan oleh yang bersangkutan.";
		return;
	}
	busy = true;
	error = null;
	notice = null;
	try {
		await session.client.apiWrite(`/sign/${encodeURIComponent(id)}/signers`, {
			method: "POST",
			body: JSON.stringify({
				signer_user_id: selectedUserId,
				signer_name: signerName.trim(),
				signer_role: signerRole.trim() || undefined,
				step_order: Number(stepOrder) || signers.length + 1,
			}),
		});
		selectedUserId = "";
		signerName = "";
		signerRole = "";
		notice = "Penanda tangan ditambahkan.";
		await loadSigners();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal menambah penanda tangan.";
	} finally {
		busy = false;
	}
}

async function coSign(signerId: string, decision: "SIGNED" | "DECLINED") {
	if (!id) return;
	busy = true;
	error = null;
	notice = null;
	try {
		await session.client.apiWrite(`/sign/${encodeURIComponent(id)}/sign`, {
			method: "POST",
			body: JSON.stringify({ signer_id: signerId, decision }),
		});
		notice =
			decision === "SIGNED"
				? "Tanda tangan berhasil dicatat."
				: "Penolakan tanda tangan dicatat.";
		await loadSigners();
	} catch (err) {
		error = err instanceof Error ? err.message : "Gagal memproses tanda tangan.";
	} finally {
		busy = false;
	}
}

$effect(() => {
	void id;
	void loadSigners();
	void loadUsers();
});
</script>

<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h2 class="text-base font-semibold text-slate-900">Verifikasi keaslian dokumen</h2>
			<p class="text-xs text-slate-600">Tautan publik, sidik jari SHA-256, dan daftar multi-penanda tangan berurutan.</p>
		</div>
		<StatusBadge value={String(row.status ?? "SEALED")} />
	</div>
	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}
	<dl class="grid gap-2 rounded-lg bg-slate-50 p-3 text-xs sm:grid-cols-2">
		<div>
			<dt class="text-slate-500">ID Dokumen</dt>
			<dd class="font-mono text-slate-900">{id || "-"}</dd>
		</div>
		<div>
			<dt class="text-slate-500">SHA-256</dt>
			<dd class="truncate font-mono text-slate-900" title={sha256}>{sha256}</dd>
		</div>
		{#if qrPlacement}
			<div>
				<dt class="text-slate-500">Blok QR verifikasi</dt>
				<dd class="text-slate-900">
					Halaman {qrPlacement.page ?? 1} · X {qrPlacement.x_mm ?? 0} mm, Y {qrPlacement.y_mm ?? 0} mm, Ukuran {qrPlacement.size_mm ?? 24} mm
					{#if qrPlacement.label}<span class="text-slate-600"> · {qrPlacement.label}</span>{/if}
				</dd>
			</div>
		{/if}
		{#if signatureBlocks.length > 0}
			<div class="sm:col-span-2">
				<dt class="text-slate-500">Blok tanda tangan (per penanda tangan)</dt>
				<dd class="mt-0.5 space-y-0.5 text-slate-900">
					{#each signatureBlocks as b, i (i)}
						<div>
							#{b.step_order ?? i + 1} · {b.signer_name ?? "Penanda tangan"}: Hal. {b.page ?? 1}, X {b.x_mm ?? 0} mm, Y {b.y_mm ?? 0} mm ({b.width_mm ?? 52}×{b.height_mm ?? 24} mm)
						</div>
					{/each}
				</dd>
			</div>
		{/if}
		{#if docNote}
			<div>
				<dt class="text-slate-500">Catatan</dt>
				<dd class="text-slate-900">{docNote}</dd>
			</div>
		{/if}
	</dl>
	{#if verifyPath}
		<div class="flex flex-wrap gap-2">
			<Button size="sm" variant="primary" href={verifyPath} icon="external-link">Buka halaman verifikasi</Button>
			<Button size="sm" variant="secondary" onclick={() => void copyLink()}>
				<Icon name="copy" size={14} /> Salin tautan
			</Button>
		</div>
	{/if}

	<div class="space-y-2 border-t border-slate-200 pt-3">
		<h3 class="text-sm font-semibold text-slate-900">Alur multi-penanda tangan</h3>
		<p class="text-xs text-slate-600">Setiap slot tanda tangan hanya dapat diproses oleh akun penanda tangan yang ditugaskan sesuai urutan tahap.</p>
		<form class="grid gap-2 sm:grid-cols-5" onsubmit={addSigner}>
			<select
				class={controlClass}
				required
				value={selectedUserId}
				aria-label="Akun penanda tangan"
				onchange={(e) => onSelectUser((e.currentTarget as HTMLSelectElement).value)}
			>
				<option value="">Pilih akun…</option>
				{#each users as u (u.id)}
					<option value={u.id}>{u.label}{u.hint ? ` (${u.hint})` : ""}</option>
				{/each}
			</select>
			<input class={controlClass} required placeholder="Nama penanda tangan" bind:value={signerName} />
			<input class={controlClass} placeholder="Jabatan (opsional)" bind:value={signerRole} />
			<input class="{controlMonoClass} w-full" type="number" min="1" bind:value={stepOrder} aria-label="Urutan tanda tangan" />
			<Button type="submit" size="sm" variant="secondary" loading={busy}>Tambah penanda tangan</Button>
		</form>
		{#if loadingSigners}
			<p class="text-xs text-slate-500">Memuat daftar penanda tangan…</p>
		{:else if signers.length === 0}
			<p class="text-xs text-slate-500">Dokumen ini disegel satu penanda tangan. Tambahkan slot di atas bila memerlukan tanda tangan berurutan.</p>
		{:else}
			<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200">
				{#each signers as s (s.id)}
					<li class="flex flex-wrap items-center justify-between gap-2 px-3 py-2 text-xs">
						<div>
							<p class="font-semibold text-slate-900">
								#{s.step_order} · {s.signer_name}
								{#if s.signer_role}<span class="font-normal text-slate-500">({s.signer_role})</span>{/if}
							</p>
							{#if s.signed_at}
								<p class="text-slate-500">{dateTimeShortId(s.signed_at)}</p>
							{/if}
						</div>
						<div class="flex flex-wrap items-center gap-2">
							<StatusBadge value={s.status} />
							{#if canActOn(s)}
								<Button size="sm" variant="primary" disabled={busy} onclick={() => void coSign(s.id, "SIGNED")}>Tanda tangani</Button>
								<Button size="sm" variant="danger" disabled={busy} onclick={() => void coSign(s.id, "DECLINED")}>Tolak</Button>
							{:else if s.status === "PENDING"}
								<span class="text-[11px] text-slate-600">{pendingReason(s)}</span>
							{/if}
						</div>
					</li>
				{/each}
			</ul>
		{/if}
	</div>
</section>
