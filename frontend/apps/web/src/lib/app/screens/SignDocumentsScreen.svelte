<script lang="ts">
// Dedicated studio screen for /modules/sign/documents:
// - Upload external PDF (up to 5 MB) with live preview
// - Separate, independent placement for:
//   1. QR Verification Block (links to /verify/token/... when scanned)
//   2. Signature Block per signer (one independent rectangular slot per signer for signing)
// - Multi-signer sequential slots bound to workspace user accounts
// - List, inspect, download, and revoke sealed documents
import { onDestroy, onMount } from "svelte";
import { session } from "#lib";
import { LoadingState } from "@edutren/ui";
import { dateTimeShortId } from "../../shared/core/format";
import type { Row } from "../../shared/core/index";
import { controlClass, fieldLabelClass, fieldLabelTextClass } from "../../shared/ui/form/control";
import { Banner, Button, Dialog, EmptyState, Icon, PageHeader, StatusBadge } from "../../shared/ui/index";
import SignVerificationPanel from "../panels/SignVerificationPanel.svelte";

const { code = "sign" }: { code?: string; viewKey?: string; portal?: boolean } = $props();

interface RefUser {
	id: string;
	label: string;
	hint?: string | null;
}

interface SignerPlacement {
	page: number;
	x_mm: number;
	y_mm: number;
	width_mm: number;
	height_mm: number;
}

interface SignerDraft {
	id: string;
	signer_user_id: string;
	signer_name: string;
	signer_role: string;
	step_order: number;
	placement: SignerPlacement;
}

interface QrPlacementState {
	enabled: boolean;
	page: number;
	x_mm: number;
	y_mm: number;
	size_mm: number;
	label: string;
}

interface SignDocRow extends Row {
	title: string;
	sha256_hex: string;
	verification_url: string;
	status: string;
	signed_at: string;
	document_meta_json?: Record<string, unknown>;
}

const PAPER_DIMS: Record<"A4" | "F4" | "LETTER", [number, number]> = {
	A4: [210, 297],
	F4: [215, 330],
	LETTER: [215.9, 279.4],
};

function detectClosestPaper(
	widthMm: number,
	heightMm: number,
): { paper: "A4" | "F4" | "LETTER"; orientation: "portrait" | "landscape" } {
	const isLandscape = widthMm > heightMm;
	const shortSide = Math.min(widthMm, heightMm);
	const longSide = Math.max(widthMm, heightMm);
	let best: "A4" | "F4" | "LETTER" = "A4";
	let bestDiff = Number.POSITIVE_INFINITY;
	for (const key of ["A4", "F4", "LETTER"] as const) {
		const [pw, ph] = PAPER_DIMS[key];
		const diff = Math.abs(shortSide - pw) + Math.abs(longSide - ph);
		if (diff < bestDiff) {
			bestDiff = diff;
			best = key;
		}
	}
	return { paper: best, orientation: isLandscape ? "landscape" : "portrait" };
}

type PdfDocLike = {
	numPages: number;
	getPage: (pageNumber: number) => Promise<{
		getViewport: (params: { scale: number }) => { width: number; height: number };
		render: (params: {
			canvas: HTMLCanvasElement;
			viewport: { width: number; height: number };
		}) => { promise: Promise<void>; cancel: () => void };
	}>;
	destroy: () => Promise<void> | void;
};

const PT_TO_MM = 25.4 / 72;

function defaultSignerPlacement(order: number): SignerPlacement {
	const x = order % 2 === 1 ? 136 : 22;
	const y = 218 - Math.floor((order - 1) / 2) * 34;
	return {
		page: 1,
		x_mm: x,
		y_mm: Math.max(20, y),
		width_mm: 52,
		height_mm: 24,
	};
}

function newSigner(order: number): SignerDraft {
	return {
		id: `sg-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
		signer_user_id: "",
		signer_name: "",
		signer_role: "",
		step_order: order,
		placement: defaultSignerPlacement(order),
	};
}

function defaultQrPlacement(): QrPlacementState {
	return {
		enabled: true,
		page: 1,
		x_mm: 20,
		y_mm: 252,
		size_mm: 24,
		label: "Pindai untuk verifikasi",
	};
}

let loading = $state(true);
let saving = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let docs = $state<SignDocRow[]>([]);
let users = $state<RefUser[]>([]);
let search = $state("");
let statusFilter = $state("ALL");
let composerOpen = $state(false);
let selectedDoc = $state<SignDocRow | null>(null);

// Revoke dialog
let revokeTarget = $state<SignDocRow | null>(null);
let revokeReason = $state("");
let revoking = $state(false);

// Upload, paper, QR block, and per-signer blocks
let title = $state("");
let note = $state("");
let pdfFileName = $state("");
let pdfFileSize = $state(0);
let pdfBase64 = $state("");
let pdfPreviewUrl = $state<string | null>(null);
let pdfPageCount = $state(0);
let pdfPageDimsMm = $state<{ widthMm: number; heightMm: number } | null>(null);
let pdfLoadedVersion = $state(0);
let pdfRendering = $state(false);
let pdfRenderError = $state<string | null>(null);
let pdfHasRenderedPage = $state(false);
let showGrid = $state(true);
let pdfCanvasEl = $state<HTMLCanvasElement | null>(null);
// Keep PDF.js instances non-reactive so Svelte 5 proxies never break private fields.
let pdfDocInstance: PdfDocLike | null = null;
let pdfRenderTask: { cancel: () => void } | null = null;
let pdfRenderSeq = 0;
let pdfLoadSeq = 0;
let paper = $state<"A4" | "F4" | "LETTER">("A4");
let orientation = $state<"portrait" | "landscape">("portrait");
let canvasPage = $state(1);
let activeBlock = $state<string>("qr"); // "qr" or signer draft id
let qrPlacement = $state<QrPlacementState>(defaultQrPlacement());
let signers = $state<SignerDraft[]>([newSigner(1)]);

const canWrite = $derived(
	!session.viewOnly("sign") &&
		(session.isSuperadmin ||
			session.permissions.length === 0 ||
			session.permissions.includes("HR_WRITE") ||
			session.permissions.includes("LETTER_PROCESS") ||
			session.permissions.includes("APPROVE")),
);
const canRevoke = $derived(
	!session.viewOnly("sign") &&
		(session.isSuperadmin ||
			session.permissions.includes("MANAGE") ||
			session.permissions.includes("APPROVE")),
);

const pageDims = $derived.by(() => {
	if (pdfPageDimsMm && pdfPageDimsMm.widthMm > 0 && pdfPageDimsMm.heightMm > 0) {
		return pdfPageDimsMm;
	}
	const [w, h] = PAPER_DIMS[paper];
	return orientation === "landscape"
		? { widthMm: h, heightMm: w }
		: { widthMm: w, heightMm: h };
});

const activeSignerIdx = $derived(
	activeBlock === "qr" ? -1 : signers.findIndex((s) => s.id === activeBlock),
);
const activeSigner = $derived(activeSignerIdx >= 0 ? signers[activeSignerIdx] : null);

const filteredDocs = $derived(
	docs.filter((doc) => {
		if (statusFilter !== "ALL" && doc.status !== statusFilter) return false;
		const needle = search.trim().toLowerCase();
		if (!needle) return true;
		return (
			doc.title.toLowerCase().includes(needle) ||
			doc.sha256_hex.toLowerCase().includes(needle)
		);
	}),
);

// Interactive drag state shared cleanly across QR block and each signer block
let sheetEl = $state<HTMLDivElement | null>(null);
let draggingBlock = $state<string | null>(null);
let dragStart = { clientX: 0, clientY: 0, startXmm: 0, startYmm: 0, pxPerMm: 1 };

function clampBox(xMm: number, yMm: number, wMm: number, hMm: number): [number, number] {
	const maxX = Math.max(0, pageDims.widthMm - wMm);
	const maxY = Math.max(0, pageDims.heightMm - hMm);
	return [
		Math.round(Math.max(0, Math.min(maxX, xMm)) * 2) / 2,
		Math.round(Math.max(0, Math.min(maxY, yMm)) * 2) / 2,
	];
}

function applyQrPreset(preset: "bottom-left" | "bottom-center" | "bottom-right" | "top-right") {
	const pad = 16;
	const sz = qrPlacement.size_mm;
	if (preset === "bottom-left") {
		qrPlacement = { ...qrPlacement, x_mm: pad, y_mm: Math.max(0, pageDims.heightMm - sz - pad) };
	} else if (preset === "bottom-center") {
		qrPlacement = {
			...qrPlacement,
			x_mm: Math.round(((pageDims.widthMm - sz) / 2) * 2) / 2,
			y_mm: Math.max(0, pageDims.heightMm - sz - pad),
		};
	} else if (preset === "top-right") {
		qrPlacement = { ...qrPlacement, x_mm: Math.max(0, pageDims.widthMm - sz - pad), y_mm: pad };
	} else {
		qrPlacement = {
			...qrPlacement,
			x_mm: Math.max(0, pageDims.widthMm - sz - pad),
			y_mm: Math.max(0, pageDims.heightMm - sz - pad),
		};
	}
}

function applySignerPreset(idx: number, preset: "bottom-left" | "bottom-center" | "bottom-right") {
	const sg = signers[idx];
	if (!sg) return;
	const pad = 18;
	const { width_mm, height_mm } = sg.placement;
	const y = Math.max(0, pageDims.heightMm - height_mm - 50);
	const x =
		preset === "bottom-left"
			? pad
			: preset === "bottom-center"
				? Math.round(((pageDims.widthMm - width_mm) / 2) * 2) / 2
				: Math.max(0, pageDims.widthMm - width_mm - pad);
	updateSignerPlacement(idx, { x_mm: x, y_mm: y });
}

function selectBlock(blockId: string, page?: number) {
	activeBlock = blockId;
	if (typeof page === "number" && page >= 1) canvasPage = page;
}

function startDrag(event: PointerEvent, blockId: string, startXmm: number, startYmm: number) {
	if (event.button !== 0 || !sheetEl) return;
	event.preventDefault();
	event.stopPropagation();
	activeBlock = blockId;
	const rect = sheetEl.getBoundingClientRect();
	dragStart = {
		clientX: event.clientX,
		clientY: event.clientY,
		startXmm,
		startYmm,
		pxPerMm: rect.width / pageDims.widthMm,
	};
	draggingBlock = blockId;
	(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
}

function moveDrag(event: PointerEvent) {
	if (!draggingBlock) return;
	event.preventDefault();
	const dx = (event.clientX - dragStart.clientX) / dragStart.pxPerMm;
	const dy = (event.clientY - dragStart.clientY) / dragStart.pxPerMm;
	if (draggingBlock === "qr") {
		const [x, y] = clampBox(
			dragStart.startXmm + dx,
			dragStart.startYmm + dy,
			qrPlacement.size_mm,
			qrPlacement.size_mm,
		);
		qrPlacement = { ...qrPlacement, x_mm: x, y_mm: y };
		return;
	}
	const idx = signers.findIndex((s) => s.id === draggingBlock);
	if (idx < 0) return;
	const p = signers[idx].placement;
	const [x, y] = clampBox(dragStart.startXmm + dx, dragStart.startYmm + dy, p.width_mm, p.height_mm);
	updateSignerPlacement(idx, { x_mm: x, y_mm: y });
}

function endDrag(event: PointerEvent) {
	if (!draggingBlock) return;
	draggingBlock = null;
	try {
		(event.currentTarget as HTMLElement).releasePointerCapture(event.pointerId);
	} catch {
		// already released
	}
}

function nudgeBlock(event: KeyboardEvent, blockId: string) {
	const step = event.shiftKey ? 5 : 1;
	let dx = 0;
	let dy = 0;
	if (event.key === "ArrowLeft") dx = -step;
	else if (event.key === "ArrowRight") dx = step;
	else if (event.key === "ArrowUp") dy = -step;
	else if (event.key === "ArrowDown") dy = step;
	else return;
	event.preventDefault();
	activeBlock = blockId;
	if (blockId === "qr") {
		const [x, y] = clampBox(
			qrPlacement.x_mm + dx,
			qrPlacement.y_mm + dy,
			qrPlacement.size_mm,
			qrPlacement.size_mm,
		);
		qrPlacement = { ...qrPlacement, x_mm: x, y_mm: y };
		return;
	}
	const idx = signers.findIndex((s) => s.id === blockId);
	if (idx < 0) return;
	const p = signers[idx].placement;
	const [x, y] = clampBox(p.x_mm + dx, p.y_mm + dy, p.width_mm, p.height_mm);
	updateSignerPlacement(idx, { x_mm: x, y_mm: y });
}

function clearPdfPreview() {
	pdfLoadSeq += 1;
	pdfRenderSeq += 1;
	if (pdfRenderTask) {
		try {
			pdfRenderTask.cancel();
		} catch {
			// ignore cancellation race
		}
		pdfRenderTask = null;
	}
	if (pdfDocInstance) {
		try {
			void pdfDocInstance.destroy();
		} catch {
			// ignore destroy race
		}
		pdfDocInstance = null;
	}
	if (pdfPreviewUrl) {
		URL.revokeObjectURL(pdfPreviewUrl);
		pdfPreviewUrl = null;
	}
	pdfPageCount = 0;
	pdfPageDimsMm = null;
	pdfRendering = false;
	pdfRenderError = null;
	pdfHasRenderedPage = false;
	showGrid = true;
}

function clampBlocksToCurrentDims() {
	const [qx, qy] = clampBox(
		qrPlacement.x_mm,
		qrPlacement.y_mm,
		qrPlacement.size_mm,
		qrPlacement.size_mm,
	);
	if (qx !== qrPlacement.x_mm || qy !== qrPlacement.y_mm) {
		qrPlacement = { ...qrPlacement, x_mm: qx, y_mm: qy };
	}
	signers = signers.map((sg) => {
		const [sx, sy] = clampBox(
			sg.placement.x_mm,
			sg.placement.y_mm,
			sg.placement.width_mm,
			sg.placement.height_mm,
		);
		if (sx === sg.placement.x_mm && sy === sg.placement.y_mm) return sg;
		return { ...sg, placement: { ...sg.placement, x_mm: sx, y_mm: sy } };
	});
}

async function loadPdfDocument(buf: ArrayBuffer) {
	if (typeof window === "undefined") return;
	const seq = ++pdfLoadSeq;
	pdfRendering = true;
	pdfRenderError = null;
	try {
		const [pdfjs, workerMod] = await Promise.all([
			import("pdfjs-dist"),
			import("pdfjs-dist/build/pdf.worker.min.mjs?url"),
		]);
		if (seq !== pdfLoadSeq) return;
		pdfjs.GlobalWorkerOptions.workerSrc = workerMod.default;
		const loadingTask = pdfjs.getDocument({ data: new Uint8Array(buf.slice(0)) });
		const doc = (await loadingTask.promise) as unknown as PdfDocLike;
		if (seq !== pdfLoadSeq) {
			void doc.destroy();
			return;
		}
		pdfDocInstance = doc;
		pdfPageCount = doc.numPages;
		canvasPage = 1;
		const firstPage = await doc.getPage(1);
		if (seq !== pdfLoadSeq) return;
		const vp = firstPage.getViewport({ scale: 1 });
		const widthMm = Math.round(vp.width * PT_TO_MM * 10) / 10;
		const heightMm = Math.round(vp.height * PT_TO_MM * 10) / 10;
		if (widthMm > 0 && heightMm > 0) {
			pdfPageDimsMm = { widthMm, heightMm };
			const detected = detectClosestPaper(widthMm, heightMm);
			paper = detected.paper;
			orientation = detected.orientation;
			clampBlocksToCurrentDims();
		}
		showGrid = false;
		pdfLoadedVersion += 1;
	} catch (e) {
		if (seq !== pdfLoadSeq) return;
		pdfDocInstance = null;
		pdfPageCount = 0;
		pdfPageDimsMm = null;
		pdfHasRenderedPage = false;
		pdfRendering = false;
		showGrid = true;
		pdfRenderError =
			e instanceof Error
				? `Pratinjau kanvas gagal dirender (${e.message}). Gunakan pratinjau PDF cadangan di bawah.`
				: "Pratinjau kanvas gagal dirender. Gunakan pratinjau PDF cadangan di bawah.";
	}
}

async function renderPdfPage(pageNumber: number) {
	const doc = pdfDocInstance;
	const canvas = pdfCanvasEl;
	if (!doc || !canvas || typeof window === "undefined") return;
	const safePage = Math.max(1, Math.min(doc.numPages, Math.floor(pageNumber) || 1));
	if (pdfRenderTask) {
		try {
			pdfRenderTask.cancel();
		} catch {
			// ignore cancellation race
		}
		pdfRenderTask = null;
	}
	const seq = ++pdfRenderSeq;
	pdfRendering = true;
	pdfRenderError = null;
	try {
		const page = await doc.getPage(safePage);
		if (seq !== pdfRenderSeq) return;
		const baseVp = page.getViewport({ scale: 1 });
		const widthMm = Math.round(baseVp.width * PT_TO_MM * 10) / 10;
		const heightMm = Math.round(baseVp.height * PT_TO_MM * 10) / 10;
		if (
			widthMm > 0 &&
			heightMm > 0 &&
			(!pdfPageDimsMm ||
				Math.abs(pdfPageDimsMm.widthMm - widthMm) > 0.5 ||
				Math.abs(pdfPageDimsMm.heightMm - heightMm) > 0.5)
		) {
			pdfPageDimsMm = { widthMm, heightMm };
			const detected = detectClosestPaper(widthMm, heightMm);
			paper = detected.paper;
			orientation = detected.orientation;
			clampBlocksToCurrentDims();
		}
		const dpr = Math.min(window.devicePixelRatio || 1, 2);
		const targetWidthPx = Math.min(1600, Math.round(Math.max(440, canvas.clientWidth || 440) * dpr));
		const scale = targetWidthPx / Math.max(1, baseVp.width);
		const viewport = page.getViewport({ scale });
		canvas.width = Math.max(1, Math.floor(viewport.width));
		canvas.height = Math.max(1, Math.floor(viewport.height));
		const task = page.render({ canvas, viewport });
		pdfRenderTask = task;
		await task.promise;
		if (seq !== pdfRenderSeq) return;
		pdfRenderTask = null;
		pdfHasRenderedPage = true;
	} catch (e) {
		if (seq !== pdfRenderSeq) return;
		const errName = e && typeof e === "object" && "name" in e ? String(e.name) : "";
		if (errName === "RenderingCancelledException") return;
		pdfHasRenderedPage = false;
		showGrid = true;
		pdfRenderError =
			e instanceof Error
				? `Halaman ${safePage} gagal dirender (${e.message}).`
				: `Halaman ${safePage} gagal dirender.`;
	} finally {
		if (seq === pdfRenderSeq) {
			pdfRendering = false;
		}
	}
}

$effect(() => {
	const ver = pdfLoadedVersion;
	const pg = canvasPage;
	const canvas = pdfCanvasEl;
	if (ver > 0 && canvas && pdfDocInstance) {
		void renderPdfPage(pg);
	}
});

onDestroy(() => {
	clearPdfPreview();
});

async function loadData() {
	loading = true;
	error = null;
	try {
		const [docRes, userRes] = await Promise.all([
			session.client.apiList<{ data?: SignDocRow[] }>("/sign", "limit=100"),
			session.client
				.apiList<{ data?: RefUser[] }>("/refs/users", "limit=200")
				.catch(() => ({ data: [] as RefUser[] })),
		]);
		docs = Array.isArray(docRes?.data) ? docRes.data : [];
		users = Array.isArray(userRes?.data) ? userRes.data : [];
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat daftar dokumen.";
	} finally {
		loading = false;
	}
}

onMount(() => {
	void loadData();
});

async function handleFileSelect(event: Event) {
	const input = event.currentTarget as HTMLInputElement;
	const file = input.files?.[0];
	input.value = "";
	if (!file) return;
	error = null;
	if (file.type !== "application/pdf" && !file.name.toLowerCase().endsWith(".pdf")) {
		error = "Berkas harus berformat PDF.";
		return;
	}
	if (file.size === 0 || file.size > 5 * 1024 * 1024) {
		error = "Ukuran berkas PDF maksimal 5 MB.";
		return;
	}
	const buf = await file.arrayBuffer();
	const header = new TextDecoder().decode(new Uint8Array(buf.slice(0, 5)));
	if (header !== "%PDF-") {
		error = "Isi berkas bukan dokumen PDF yang valid.";
		return;
	}
	const dataUrl = await new Promise<string>((resolve, reject) => {
		const r = new FileReader();
		r.onload = () => resolve(String(r.result));
		r.onerror = () => reject(new Error("Gagal membaca berkas PDF."));
		r.readAsDataURL(file);
	});
	clearPdfPreview();
	pdfPreviewUrl = URL.createObjectURL(file);
	pdfBase64 = dataUrl;
	pdfFileName = file.name;
	pdfFileSize = file.size;
	if (!title.trim()) {
		title = file.name.replace(/\.pdf$/i, "").slice(0, 200);
	}
	void loadPdfDocument(buf);
}

function updateSigner(idx: number, patch: Partial<SignerDraft>) {
	signers = signers.map((s, i) => (i === idx ? { ...s, ...patch } : s));
}

function updateSignerPlacement(idx: number, patch: Partial<SignerPlacement>) {
	signers = signers.map((s, i) =>
		i === idx ? { ...s, placement: { ...s.placement, ...patch } } : s,
	);
}

function moveSigner(idx: number, dir: -1 | 1) {
	const to = idx + dir;
	if (to < 0 || to >= signers.length) return;
	const next = [...signers];
	const [item] = next.splice(idx, 1);
	next.splice(to, 0, item);
	signers = next.map((s, i) => ({ ...s, step_order: i + 1 }));
}

function removeSigner(idx: number) {
	const removedId = signers[idx]?.id;
	signers = signers.filter((_, i) => i !== idx).map((s, i) => ({ ...s, step_order: i + 1 }));
	if (activeBlock === removedId) activeBlock = signers[0]?.id ?? "qr";
}

function addSigner() {
	const created = newSigner(signers.length + 1);
	created.placement = { ...created.placement, page: canvasPage };
	signers = [...signers, created];
	activeBlock = created.id;
}

function resetComposer() {
	title = "";
	note = "";
	pdfFileName = "";
	pdfFileSize = 0;
	pdfBase64 = "";
	clearPdfPreview();
	paper = "A4";
	orientation = "portrait";
	canvasPage = 1;
	activeBlock = "qr";
	qrPlacement = defaultQrPlacement();
	signers = [newSigner(1)];
}

async function submitUpload(event: SubmitEvent) {
	event.preventDefault();
	error = null;
	notice = null;
	if (!title.trim()) {
		error = "Judul dokumen wajib diisi.";
		return;
	}
	if (!pdfBase64) {
		error = "Pilih berkas PDF terlebih dahulu.";
		return;
	}
	const missingUser = signers.find((s) => !s.signer_user_id);
	if (missingUser) {
		error = "Pilih akun pengguna untuk setiap penanda tangan.";
		return;
	}
	const missingName = signers.find((s) => !s.signer_name.trim());
	if (missingName) {
		error = "Nama lengkap setiap penanda tangan wajib diisi.";
		return;
	}
	saving = true;
	try {
		const res = await session.client.apiWrite<SignDocRow>("/sign/upload-pdf", {
			method: "POST",
			body: JSON.stringify({
				title: title.trim(),
				pdf_base64: pdfBase64,
				paper,
				orientation,
				note: note.trim() || undefined,
				qr_placement: qrPlacement.enabled
					? {
							enabled: true,
							page: Number(qrPlacement.page) || 1,
							x_mm: qrPlacement.x_mm,
							y_mm: qrPlacement.y_mm,
							size_mm: qrPlacement.size_mm,
							paper,
							orientation,
							label: qrPlacement.label.trim() || undefined,
						}
					: { enabled: false, page: 1, x_mm: 0, y_mm: 0 },
				signers: signers.map((s, idx) => ({
					signer_user_id: s.signer_user_id,
					signer_name: s.signer_name.trim(),
					signer_role: s.signer_role.trim() || undefined,
					step_order: Number(s.step_order) || idx + 1,
					placement: {
						page: Number(s.placement.page) || 1,
						x_mm: s.placement.x_mm,
						y_mm: s.placement.y_mm,
						width_mm: s.placement.width_mm,
						height_mm: s.placement.height_mm,
					},
				})),
			}),
		});
		notice = `Dokumen "${res.data.title}" berhasil disegel dan diajukan ke ${signers.length} penanda tangan.`;
		composerOpen = false;
		resetComposer();
		await loadData();
		selectedDoc = res.data;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal mengunggah dan mengajukan dokumen.";
	} finally {
		saving = false;
	}
}

async function downloadPdf(doc: SignDocRow) {
	error = null;
	try {
		const res = await fetch(`/api/v1/sign/${encodeURIComponent(doc.id)}/pdf`, {
			credentials: "include",
		});
		if (!res.ok) throw new Error("Gagal mengunduh berkas PDF.");
		const blob = await res.blob();
		const url = URL.createObjectURL(blob);
		const a = document.createElement("a");
		a.href = url;
		a.download = `${doc.title.replace(/[^a-zA-Z0-9_-]+/g, "-") || "dokumen"}.pdf`;
		a.click();
		URL.revokeObjectURL(url);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal mengunduh berkas PDF.";
	}
}

async function confirmRevoke() {
	if (!revokeTarget || !revokeReason.trim()) return;
	revoking = true;
	error = null;
	try {
		await session.client.apiWrite(`/sign/${encodeURIComponent(revokeTarget.id)}/revoke`, {
			method: "POST",
			body: JSON.stringify({ reason: revokeReason.trim() }),
		});
		notice = `Dokumen "${revokeTarget.title}" berhasil dicabut.`;
		if (selectedDoc?.id === revokeTarget.id) selectedDoc = null;
		revokeTarget = null;
		revokeReason = "";
		await loadData();
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal mencabut dokumen.";
	} finally {
		revoking = false;
	}
}

function qrSummary(doc: SignDocRow): string {
	const q = doc.document_meta_json?.qr_placement as Record<string, unknown> | undefined;
	if (!q || typeof q !== "object") return "Nonaktif";
	return `Hal. ${q.page ?? 1} (${q.x_mm ?? 0}, ${q.y_mm ?? 0} mm)`;
}

function signerBlocksSummary(doc: SignDocRow): string {
	const blocks = doc.document_meta_json?.signature_blocks;
	if (!Array.isArray(blocks) || blocks.length === 0) return "-";
	return `${blocks.length} blok`;
}
</script>

<div class="space-y-4">
	<PageHeader
		title="Dokumen bertanda tangan"
		description="Unggah dokumen PDF (maksimal 5 MB), atur lokasi blok QR verifikasi dan blok tanda tangan tiap penanda tangan secara terpisah, lalu ajukan penandatanganan berurutan."
		icon="pen"
		crumbs={[
			{ label: "Admin", href: "/" },
			{ label: "Tanda Tangan Elektronik", href: `/modules/${code}` },
			{ label: "Dokumen bertanda tangan" },
		]}
	>
		{#snippet actions()}
			{#if canWrite}
				<Button
					variant="primary"
					icon="plus"
					onclick={() => {
						error = null;
						composerOpen = !composerOpen;
					}}
				>
					{composerOpen ? "Tutup formulir" : "Unggah & ajukan TTD"}
				</Button>
			{/if}
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	{#if composerOpen}
		<form class="space-y-5 rounded-xl border border-teal-200 bg-white p-4 shadow-sm sm:p-5" onsubmit={submitUpload}>
			<div class="flex items-start justify-between gap-2 border-b border-slate-100 pb-3">
				<div>
					<h2 class="text-base font-semibold text-slate-900">Unggah PDF &amp; atur blok QR serta tanda tangan</h2>
					<p class="text-xs text-slate-600">
						<strong>Blok QR</strong> mengarahkan pemindaian ke halaman verifikasi keaslian dokumen. <strong>Blok tanda tangan</strong> mengatur posisi tanda tangan untuk masing-masing penanda tangan saat memproses sign. Berkas PDF asli disegel apa adanya (SHA-256).
					</p>
				</div>
				<button
					type="button"
					class="grid size-10 shrink-0 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-slate-100 focus-visible:outline-2 focus-visible:outline-teal-700"
					aria-label="Tutup formulir"
					onclick={() => (composerOpen = false)}
				>
					<Icon name="x" size={16} />
				</button>
			</div>

			<div class="grid gap-5 xl:grid-cols-[minmax(0,1.05fr)_minmax(0,0.95fr)]">
				<!-- Left: PDF upload + Signers list -->
				<div class="space-y-4">
					<section class="space-y-3 rounded-lg border border-slate-200 p-3.5">
						<h3 class="text-sm font-semibold text-slate-900">1. Dokumen PDF</h3>
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Judul dokumen <span class="text-rose-600">*</span></span>
							<input class={controlClass} maxlength="200" required bind:value={title} placeholder="Contoh: Perjanjian Kerja Sama Komite 2026" />
						</label>
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Berkas PDF <span class="text-rose-600">*</span></span>
							<span class="flex min-h-14 cursor-pointer flex-wrap items-center justify-between gap-2 rounded-md border border-dashed border-slate-300 bg-slate-50 px-3 py-2 text-xs hover:bg-slate-100">
								<span class="flex min-w-0 items-center gap-2 text-slate-700">
									<Icon name="upload" size={16} />
									{#if pdfFileName}
										<span class="truncate font-medium text-slate-900">{pdfFileName}</span>
										<span class="shrink-0 text-slate-500">({Math.max(1, Math.round(pdfFileSize / 1024))} KB)</span>
									{:else}
										<span>Pilih berkas PDF (maksimal 5 MB)</span>
									{/if}
								</span>
								<span class="rounded border border-slate-300 bg-white px-2.5 py-1.5 font-medium text-slate-800">Pilih berkas</span>
								<input type="file" accept="application/pdf" class="sr-only" onchange={handleFileSelect} />
							</span>
						</label>
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Catatan untuk penanda tangan (opsional)</span>
							<textarea class="{controlClass} py-2" rows="2" maxlength="500" bind:value={note} placeholder="Arahan singkat atau nomor referensi dokumen..."></textarea>
						</label>
					</section>

					<section class="space-y-3 rounded-lg border border-slate-200 p-3.5">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<div>
								<h3 class="text-sm font-semibold text-slate-900">2. Penanda tangan &amp; urutan tahap</h3>
								<p class="text-xs text-slate-600">Tiap penanda tangan memiliki satu blok tanda tangan terpisah untuk proses sign.</p>
							</div>
							<Button size="sm" icon="plus" onclick={addSigner}>Tambah</Button>
						</div>

						<div class="space-y-2.5">
							{#each signers as sg, idx (sg.id)}
								<div
									class="space-y-2 rounded-lg border p-3 transition-colors {activeBlock === sg.id ? 'border-indigo-500 bg-indigo-50/40' : 'border-slate-200 bg-slate-50/60'}"
								>
									<div class="flex flex-wrap items-center justify-between gap-2">
										<button
											type="button"
											class="inline-flex min-h-8 items-center gap-1.5 text-xs font-semibold text-indigo-900 hover:underline focus-visible:outline-2 focus-visible:outline-indigo-700"
											onclick={() => selectBlock(sg.id, sg.placement.page)}
										>
											<Icon name="pen" size={13} />
											<span>Blok TTD #{sg.step_order} (Hal. {sg.placement.page})</span>
										</button>
										<div class="flex items-center gap-1">
											<button type="button" class="grid size-8 place-items-center rounded border border-slate-200 bg-white text-xs hover:bg-slate-50 disabled:opacity-40" aria-label="Geser atas" disabled={idx === 0} onclick={() => moveSigner(idx, -1)}>↑</button>
											<button type="button" class="grid size-8 place-items-center rounded border border-slate-200 bg-white text-xs hover:bg-slate-50 disabled:opacity-40" aria-label="Geser bawah" disabled={idx === signers.length - 1} onclick={() => moveSigner(idx, 1)}>↓</button>
											{#if signers.length > 1}
												<button type="button" class="grid size-8 place-items-center rounded border border-rose-200 bg-white text-rose-700 hover:bg-rose-50" aria-label="Hapus penanda tangan" onclick={() => removeSigner(idx)}>
													<Icon name="x" size={14} />
												</button>
											{/if}
										</div>
									</div>
									<div class="grid gap-2 sm:grid-cols-2">
										<label class={fieldLabelClass}>
											<span class="mb-1 block text-xs font-medium text-slate-700">Akun penanda tangan <span class="text-rose-600">*</span></span>
											<select
												class={controlClass}
												required
												value={sg.signer_user_id}
												onchange={(e) => {
													const uid = e.currentTarget.value;
													const found = users.find((u) => u.id === uid);
													updateSigner(idx, {
														signer_user_id: uid,
														...(found && !sg.signer_name.trim() ? { signer_name: found.label } : {}),
													});
												}}
											>
												<option value="">Pilih akun pengguna...</option>
												{#each users as u (u.id)}
													<option value={u.id}>{u.label}{u.hint ? ` (${u.hint})` : ""}</option>
												{/each}
											</select>
										</label>
										<label class={fieldLabelClass}>
											<span class="mb-1 block text-xs font-medium text-slate-700">Nama lengkap <span class="text-rose-600">*</span></span>
											<input class={controlClass} required maxlength="160" value={sg.signer_name} placeholder="Nama tercetak" oninput={(e) => updateSigner(idx, { signer_name: e.currentTarget.value })} />
										</label>
										<label class={fieldLabelClass}>
											<span class="mb-1 block text-xs font-medium text-slate-700">Jabatan</span>
											<input class={controlClass} maxlength="120" value={sg.signer_role} placeholder="Contoh: Kepala Sekolah" oninput={(e) => updateSigner(idx, { signer_role: e.currentTarget.value })} />
										</label>
										<label class={fieldLabelClass}>
											<span class="mb-1 block text-xs font-medium text-slate-700">Urutan tahap</span>
											<input class={controlClass} type="number" min="1" value={sg.step_order} oninput={(e) => updateSigner(idx, { step_order: Math.max(1, Number(e.currentTarget.value) || 1) })} />
										</label>
									</div>
								</div>
							{/each}
						</div>
					</section>
				</div>

				<!-- Right: Separate placement inspector (QR vs TTD blocks) + interactive canvas -->
				<div class="space-y-4">
					<section class="space-y-3 rounded-lg border border-slate-200 p-3.5">
						<div class="flex flex-wrap items-start justify-between gap-2">
							<div>
								<h3 class="text-sm font-semibold text-slate-900">3. Penempatan blok di halaman</h3>
								<p class="text-xs text-slate-600">Pilih blok yang ingin diatur lalu tarik pada kanvas halaman.</p>
							</div>
							<div class="flex items-center gap-1.5 text-[11px]">
								<span class="inline-flex items-center gap-1 rounded bg-teal-50 px-2 py-0.5 font-medium text-teal-900 ring-1 ring-inset ring-teal-300">QR</span>
								<span class="inline-flex items-center gap-1 rounded bg-indigo-50 px-2 py-0.5 font-medium text-indigo-900 ring-1 ring-inset ring-indigo-300">TTD</span>
							</div>
						</div>

						<!-- Reference page settings -->
						<div class="grid grid-cols-3 gap-2">
							<label class={fieldLabelClass}>
								<span class="mb-1 block text-xs font-medium text-slate-700">Kertas</span>
								<select class={controlClass} bind:value={paper} disabled={Boolean(pdfPageDimsMm)} title={pdfPageDimsMm ? "Ukuran mengikuti halaman PDF yang diunggah" : undefined}>
									<option value="A4">A4</option>
									<option value="F4">F4</option>
									<option value="LETTER">Letter</option>
								</select>
							</label>
							<label class={fieldLabelClass}>
								<span class="mb-1 block text-xs font-medium text-slate-700">Orientasi</span>
								<select class={controlClass} bind:value={orientation} disabled={Boolean(pdfPageDimsMm)} title={pdfPageDimsMm ? "Orientasi mengikuti halaman PDF yang diunggah" : undefined}>
									<option value="portrait">Potret</option>
									<option value="landscape">Lanskap</option>
								</select>
							</label>
							<label class={fieldLabelClass}>
								<span class="mb-1 block text-xs font-medium text-slate-700">Lihat hal.</span>
								<input class={controlClass} type="number" min="1" max={pdfPageCount > 0 ? pdfPageCount : 500} bind:value={canvasPage} />
							</label>
						</div>

						<!-- Block selector pills: QR block vs each Signer block -->
						<div class="flex flex-wrap gap-1.5" role="tablist" aria-label="Pilih blok penempatan">
							<button
								type="button"
								role="tab"
								aria-selected={activeBlock === "qr"}
								class="inline-flex min-h-9 items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium focus-visible:outline-2 focus-visible:outline-teal-700 {activeBlock === 'qr' ? 'border-teal-700 bg-teal-700 text-white' : 'border-teal-300 bg-teal-50 text-teal-900 hover:bg-teal-100'}"
								onclick={() => selectBlock("qr", qrPlacement.page)}
							>
								<Icon name="qr" size={13} />
								<span>Blok QR Verifikasi</span>
							</button>
							{#each signers as sg (sg.id)}
								<button
									type="button"
									role="tab"
									aria-selected={activeBlock === sg.id}
									class="inline-flex min-h-9 items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium focus-visible:outline-2 focus-visible:outline-indigo-700 {activeBlock === sg.id ? 'border-indigo-700 bg-indigo-700 text-white' : 'border-indigo-300 bg-indigo-50 text-indigo-900 hover:bg-indigo-100'}"
									onclick={() => selectBlock(sg.id, sg.placement.page)}
								>
									<Icon name="pen" size={13} />
									<span>Blok TTD #{sg.step_order}</span>
								</button>
							{/each}
						</div>

						<!-- Interactive Page Canvas (renders uploaded PDF directly underneath draggable blocks) -->
						<div class="space-y-2 rounded-lg border border-slate-200 bg-slate-100 p-3">
							<div class="flex flex-wrap items-center justify-between gap-2 text-xs text-slate-700">
								<div class="flex flex-wrap items-center gap-1.5">
									{#if pdfPageCount > 1}
										<button
											type="button"
											class="grid size-8 place-items-center rounded border border-slate-300 bg-white text-slate-700 hover:bg-slate-50 disabled:opacity-40 focus-visible:outline-2 focus-visible:outline-teal-700"
											aria-label="Halaman sebelumnya"
											disabled={canvasPage <= 1}
											onclick={() => (canvasPage = Math.max(1, canvasPage - 1))}
										>
											‹
										</button>
									{/if}
									<span class="font-medium text-slate-800">
										{`Hal. ${canvasPage}${pdfPageCount > 0 ? ` / ${pdfPageCount}` : ""} · ${Math.round(pageDims.widthMm)}×${Math.round(pageDims.heightMm)} mm`}
									</span>
									{#if pdfPageCount > 1}
										<button
											type="button"
											class="grid size-8 place-items-center rounded border border-slate-300 bg-white text-slate-700 hover:bg-slate-50 disabled:opacity-40 focus-visible:outline-2 focus-visible:outline-teal-700"
											aria-label="Halaman berikutnya"
											disabled={canvasPage >= pdfPageCount}
											onclick={() => (canvasPage = Math.min(pdfPageCount, canvasPage + 1))}
										>
											›
										</button>
									{/if}
									{#if pdfRendering}
										<span class="text-[11px] text-slate-500">Merender PDF…</span>
									{/if}
								</div>
								<div class="flex items-center gap-2">
									{#if pdfHasRenderedPage}
										<button
											type="button"
											class="rounded border px-2 py-1 text-[11px] font-medium focus-visible:outline-2 focus-visible:outline-teal-700 {showGrid ? 'border-teal-700 bg-teal-50 text-teal-900' : 'border-slate-300 bg-white text-slate-700 hover:bg-slate-50'}"
											onclick={() => (showGrid = !showGrid)}
										>
											{showGrid ? "Sembunyikan grid" : "Tampilkan grid"}
										</button>
									{/if}
									{#if pdfPreviewUrl}
										<a href={pdfPreviewUrl} target="_blank" rel="noopener noreferrer" class="font-medium text-teal-800 underline hover:text-teal-900">
											Buka PDF asli
										</a>
									{/if}
								</div>
							</div>

							<div class="flex justify-center">
								<div
									bind:this={sheetEl}
									class="relative w-full max-w-[440px] overflow-hidden rounded border border-slate-300 bg-white shadow-sm"
									style:aspect-ratio={`${pageDims.widthMm} / ${pageDims.heightMm}`}
									aria-label="Kanvas penempatan blok QR dan tanda tangan"
								>
									<!-- Rendered PDF page layer -->
									<canvas
										bind:this={pdfCanvasEl}
										data-testid="pdf-page-canvas"
										class="pointer-events-none absolute inset-0 h-full w-full {pdfHasRenderedPage ? 'opacity-100' : 'opacity-0'}"
									></canvas>

									{#if showGrid || !pdfHasRenderedPage}
										<div class="pointer-events-none absolute inset-0 grid grid-cols-4 grid-rows-6">
											{#each Array(24) as _, i (i)}
												<div class="border-r border-b {pdfHasRenderedPage ? 'border-slate-400/35' : 'border-slate-100'}"></div>
											{/each}
										</div>
									{/if}

									{#if !pdfPreviewUrl}
										<div class="pointer-events-none absolute inset-0 flex items-center justify-center p-4 text-center">
											<span class="rounded bg-white/90 px-3 py-1.5 text-xs text-slate-500 ring-1 ring-inset ring-slate-200">
												Pilih berkas PDF agar isi halaman tampil langsung di kanvas ini
											</span>
										</div>
									{/if}

								<!-- Distinct Block 1: QR Verification Block -->
								{#if qrPlacement.enabled && qrPlacement.page === canvasPage}
									<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
									<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
									<div
										data-testid="qr-block"
										role="application"
										tabindex="0"
										aria-label="Blok QR Verifikasi (geser dengan mouse atau tombol panah)"
										class="absolute flex touch-none flex-col items-center justify-center rounded border-2 border-dashed p-0.5 text-center text-[9px] font-semibold leading-tight text-teal-950 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-700 {activeBlock === 'qr' ? 'z-20 border-teal-700 bg-teal-100/95 shadow-md' : 'z-10 border-teal-500 bg-teal-50/90'} {draggingBlock === 'qr' ? 'cursor-grabbing' : 'cursor-grab'}"
										style:left={`${(qrPlacement.x_mm / pageDims.widthMm) * 100}%`}
										style:top={`${(qrPlacement.y_mm / pageDims.heightMm) * 100}%`}
										style:width={`${(qrPlacement.size_mm / pageDims.widthMm) * 100}%`}
										style:height={`${(qrPlacement.size_mm / pageDims.heightMm) * 100}%`}
										onpointerdown={(e) => startDrag(e, "qr", qrPlacement.x_mm, qrPlacement.y_mm)}
										onpointermove={moveDrag}
										onpointerup={endDrag}
										onpointercancel={endDrag}
										onkeydown={(e) => nudgeBlock(e, "qr")}
									>
										<Icon name="qr" size={12} />
										<span class="mt-0.5 truncate max-w-full">QR</span>
									</div>
								{/if}

								<!-- Distinct Block 2+: One Signature Block per Signer -->
								{#each signers as sg (sg.id)}
									{#if sg.placement.page === canvasPage}
										<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
										<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
										<div
											data-testid={`signer-block-${sg.step_order}`}
											role="application"
											tabindex="0"
											aria-label={`Blok tanda tangan tahap ${sg.step_order} (geser dengan mouse atau tombol panah)`}
											class="absolute flex touch-none flex-col items-center justify-center rounded border-2 px-1 text-center text-[9px] font-semibold leading-tight text-indigo-950 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-indigo-700 {activeBlock === sg.id ? 'z-20 border-indigo-700 bg-indigo-100/95 shadow-md' : 'z-10 border-indigo-400 bg-indigo-50/90'} {draggingBlock === sg.id ? 'cursor-grabbing' : 'cursor-grab'}"
											style:left={`${(sg.placement.x_mm / pageDims.widthMm) * 100}%`}
											style:top={`${(sg.placement.y_mm / pageDims.heightMm) * 100}%`}
											style:width={`${(sg.placement.width_mm / pageDims.widthMm) * 100}%`}
											style:height={`${(sg.placement.height_mm / pageDims.heightMm) * 100}%`}
											onpointerdown={(e) => startDrag(e, sg.id, sg.placement.x_mm, sg.placement.y_mm)}
											onpointermove={moveDrag}
											onpointerup={endDrag}
											onpointercancel={endDrag}
											onkeydown={(e) => nudgeBlock(e, sg.id)}
										>
											<span class="inline-flex items-center gap-0.5"><Icon name="pen" size={10} /> TTD #{sg.step_order}</span>
											<span class="max-w-full truncate text-[8px] font-normal text-indigo-900">
												{sg.signer_name || sg.signer_role || "Penanda tangan"}
											</span>
										</div>
									{/if}
								{/each}
								</div>
							</div>
						</div>

						<!-- Active block coordinates panel -->
						{#if activeBlock === "qr"}
							<div class="space-y-2.5 rounded-lg border border-teal-200 bg-teal-50/40 p-3">
								<label class="flex min-h-9 cursor-pointer items-center justify-between gap-2 text-xs font-medium text-teal-950">
									<span>Tampilkan blok QR verifikasi (scan ke halaman verifikasi)</span>
									<input type="checkbox" class="size-4 accent-teal-700" bind:checked={qrPlacement.enabled} />
								</label>
								{#if qrPlacement.enabled}
									<div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
										<label class={fieldLabelClass}>
											<span class="mb-1 block text-[11px] font-medium text-slate-700">Halaman</span>
											<input class={controlClass} type="number" min="1" max={pdfPageCount > 0 ? pdfPageCount : 500} bind:value={qrPlacement.page} oninput={() => (canvasPage = Math.max(1, Math.min(pdfPageCount > 0 ? pdfPageCount : 500, Number(qrPlacement.page) || 1)))} />
										</label>
										<label class={fieldLabelClass}>
											<span class="mb-1 block text-[11px] font-medium text-slate-700">X (mm)</span>
											<input class={controlClass} type="number" min="0" max={Math.round(pageDims.widthMm - qrPlacement.size_mm)} step="0.5" bind:value={qrPlacement.x_mm} />
										</label>
										<label class={fieldLabelClass}>
											<span class="mb-1 block text-[11px] font-medium text-slate-700">Y (mm)</span>
											<input class={controlClass} type="number" min="0" max={Math.round(pageDims.heightMm - qrPlacement.size_mm)} step="0.5" bind:value={qrPlacement.y_mm} />
										</label>
										<label class={fieldLabelClass}>
											<span class="mb-1 block text-[11px] font-medium text-slate-700">Ukuran (mm)</span>
											<input class={controlClass} type="number" min="14" max="55" step="1" bind:value={qrPlacement.size_mm} />
										</label>
									</div>
									<label class={fieldLabelClass}>
										<span class="mb-1 block text-[11px] font-medium text-slate-700">Label bawah QR</span>
										<input class={controlClass} maxlength="80" bind:value={qrPlacement.label} placeholder="Pindai untuk verifikasi" />
									</label>
									<div class="flex flex-wrap gap-1.5">
										<Button size="sm" onclick={() => applyQrPreset("bottom-left")}>Kiri bawah</Button>
										<Button size="sm" onclick={() => applyQrPreset("bottom-center")}>Tengah bawah</Button>
										<Button size="sm" onclick={() => applyQrPreset("bottom-right")}>Kanan bawah</Button>
										<Button size="sm" onclick={() => applyQrPreset("top-right")}>Kanan atas</Button>
									</div>
								{/if}
							</div>
						{:else if activeSigner && activeSignerIdx >= 0}
							<div class="space-y-2.5 rounded-lg border border-indigo-200 bg-indigo-50/40 p-3">
								<div class="text-xs font-semibold text-indigo-950">
									Blok tanda tangan #{activeSigner.step_order}: {activeSigner.signer_name || "(nama belum diisi)"}
									{#if activeSigner.signer_role}<span class="font-normal text-indigo-800"> ({activeSigner.signer_role})</span>{/if}
								</div>
								<div class="grid grid-cols-2 gap-2 sm:grid-cols-5">
									<label class={fieldLabelClass}>
										<span class="mb-1 block text-[11px] font-medium text-slate-700">Halaman</span>
										<input class={controlClass} type="number" min="1" max={pdfPageCount > 0 ? pdfPageCount : 500} value={activeSigner.placement.page} oninput={(e) => { const pg = Math.max(1, Math.min(pdfPageCount > 0 ? pdfPageCount : 500, Number(e.currentTarget.value) || 1)); updateSignerPlacement(activeSignerIdx, { page: pg }); canvasPage = pg; }} />
									</label>
									<label class={fieldLabelClass}>
										<span class="mb-1 block text-[11px] font-medium text-slate-700">X (mm)</span>
										<input class={controlClass} type="number" min="0" max={Math.round(pageDims.widthMm - activeSigner.placement.width_mm)} step="0.5" value={activeSigner.placement.x_mm} oninput={(e) => updateSignerPlacement(activeSignerIdx, { x_mm: Math.max(0, Number(e.currentTarget.value) || 0) })} />
									</label>
									<label class={fieldLabelClass}>
										<span class="mb-1 block text-[11px] font-medium text-slate-700">Y (mm)</span>
										<input class={controlClass} type="number" min="0" max={Math.round(pageDims.heightMm - activeSigner.placement.height_mm)} step="0.5" value={activeSigner.placement.y_mm} oninput={(e) => updateSignerPlacement(activeSignerIdx, { y_mm: Math.max(0, Number(e.currentTarget.value) || 0) })} />
									</label>
									<label class={fieldLabelClass}>
										<span class="mb-1 block text-[11px] font-medium text-slate-700">Lebar (mm)</span>
										<input class={controlClass} type="number" min="25" max="120" step="1" value={activeSigner.placement.width_mm} oninput={(e) => updateSignerPlacement(activeSignerIdx, { width_mm: Math.max(25, Math.min(120, Number(e.currentTarget.value) || 52)) })} />
									</label>
									<label class={fieldLabelClass}>
										<span class="mb-1 block text-[11px] font-medium text-slate-700">Tinggi (mm)</span>
										<input class={controlClass} type="number" min="12" max="60" step="1" value={activeSigner.placement.height_mm} oninput={(e) => updateSignerPlacement(activeSignerIdx, { height_mm: Math.max(12, Math.min(60, Number(e.currentTarget.value) || 24)) })} />
									</label>
								</div>
								<div class="flex flex-wrap gap-1.5">
									<Button size="sm" onclick={() => applySignerPreset(activeSignerIdx, "bottom-left")}>Kiri bawah</Button>
									<Button size="sm" onclick={() => applySignerPreset(activeSignerIdx, "bottom-center")}>Tengah bawah</Button>
									<Button size="sm" onclick={() => applySignerPreset(activeSignerIdx, "bottom-right")}>Kanan bawah</Button>
								</div>
							</div>
						{/if}

						{#if pdfRenderError && pdfPreviewUrl}
							<div class="space-y-1.5">
								<p class="rounded-md border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-900">
									{pdfRenderError}
								</p>
								<iframe
									src={pdfPreviewUrl}
									title="Pratinjau berkas PDF cadangan"
									class="h-64 w-full rounded-lg border border-slate-300 bg-white"
								></iframe>
							</div>
						{/if}
					</section>
				</div>
			</div>

			<div class="flex flex-wrap justify-end gap-2 border-t border-slate-100 pt-3">
				<Button onclick={() => (composerOpen = false)}>Batal</Button>
				<Button type="submit" variant="primary" icon="shield-check" loading={saving}>
					Segel &amp; ajukan tanda tangan
				</Button>
			</div>
		</form>
	{/if}

	{#if selectedDoc}
		<div class="space-y-2">
			<div class="flex items-center justify-between gap-2">
				<h2 class="text-sm font-semibold text-slate-900">Detail dokumen: {selectedDoc.title}</h2>
				<Button size="sm" variant="ghost" icon="x" onclick={() => (selectedDoc = null)}>Tutup detail</Button>
			</div>
			<SignVerificationPanel {code} viewKey="dokumen" row={selectedDoc} />
		</div>
	{/if}

	<div class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white px-4 py-3">
		<div class="flex flex-wrap items-center gap-2">
			<div class="relative w-full sm:w-64">
				<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
				<input
					type="search"
					aria-label="Cari dokumen bertanda tangan"
					bind:value={search}
					placeholder="Cari judul atau SHA-256..."
					class="min-h-10 w-full rounded-md border border-slate-300 bg-white pr-3 pl-9 text-sm text-slate-900 focus:border-teal-700 focus:outline-none"
				/>
			</div>
			<select class="{controlClass} !w-44" aria-label="Filter status" bind:value={statusFilter}>
				<option value="ALL">Semua status</option>
				<option value="SEALED">Tersegel</option>
				<option value="REVOKED">Dicabut</option>
			</select>
		</div>
		<div class="flex items-center gap-2 text-xs text-slate-600">
			<span class="rounded-full bg-slate-100 px-2.5 py-1 font-medium text-slate-700">{filteredDocs.length} dokumen</span>
			<Button size="sm" icon="refresh" onclick={() => void loadData()}>Muat ulang</Button>
		</div>
	</div>

	{#if loading}
		<LoadingState label="Memuat dokumen bertanda tangan..." />
	{:else if filteredDocs.length === 0}
		<EmptyState
			title="Belum ada dokumen bertanda tangan"
			description={canWrite
				? "Unggah dokumen PDF, atur lokasi blok QR dan blok tanda tangan, lalu tugaskan penanda tangan."
				: "Belum ada dokumen bertanda tangan pada ruang kerja ini."}
		>
			{#if canWrite}
				<Button variant="primary" icon="plus" onclick={() => (composerOpen = true)}>Unggah &amp; ajukan TTD</Button>
			{/if}
		</EmptyState>
	{:else}
		<div class="overflow-x-auto rounded-xl border border-slate-200 bg-white shadow-xs">
			<table class="min-w-full divide-y divide-slate-200 text-sm">
				<thead class="bg-slate-50 text-left text-xs font-semibold tracking-wide text-slate-600 uppercase">
					<tr>
						<th class="px-4 py-3">Judul</th>
						<th class="px-4 py-3">QR Verifikasi</th>
						<th class="px-4 py-3">Blok TTD</th>
						<th class="px-4 py-3">Tanggal</th>
						<th class="px-4 py-3">SHA-256</th>
						<th class="px-4 py-3">Status</th>
						<th class="px-4 py-3 text-right">Kelola</th>
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each filteredDocs as doc (doc.id)}
						<tr class="hover:bg-slate-50/70">
							<td class="px-4 py-2.5 font-medium text-slate-900">{doc.title}</td>
							<td class="px-4 py-2.5 whitespace-nowrap text-xs text-slate-600">{qrSummary(doc)}</td>
							<td class="px-4 py-2.5 whitespace-nowrap text-xs text-slate-600">{signerBlocksSummary(doc)}</td>
							<td class="px-4 py-2.5 whitespace-nowrap text-xs text-slate-600">{dateTimeShortId(doc.signed_at)}</td>
							<td class="max-w-[10rem] truncate px-4 py-2.5 font-mono text-xs text-slate-600" title={doc.sha256_hex}>{doc.sha256_hex}</td>
							<td class="px-4 py-2.5"><StatusBadge value={doc.status} /></td>
							<td class="px-4 py-2.5 text-right whitespace-nowrap">
								<div class="inline-flex flex-wrap items-center justify-end gap-1">
									<Button size="sm" variant="ghost" icon="eye" onclick={() => (selectedDoc = doc)}>Detail</Button>
									<Button size="sm" variant="ghost" icon="download" onclick={() => void downloadPdf(doc)}>PDF</Button>
									{#if canRevoke && doc.status === "SEALED"}
										<Button size="sm" variant="danger" onclick={() => { revokeTarget = doc; revokeReason = ""; }}>Cabut</Button>
									{/if}
								</div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</div>

<Dialog
	open={Boolean(revokeTarget)}
	title="Cabut tanda tangan dokumen"
	description="Dokumen yang dicabut tidak dapat diverifikasi kembali. Alasan dicatat dalam log audit."
	onClose={() => (revokeTarget = null)}
>
	<label class={fieldLabelClass}>
		<span class={fieldLabelTextClass}>Alasan pencabutan</span>
		<textarea class="{controlClass} py-2" rows="3" bind:value={revokeReason} placeholder="Tuliskan alasan pencabutan..."></textarea>
	</label>
	{#snippet footer()}
		<Button onclick={() => (revokeTarget = null)}>Batal</Button>
		<Button variant="danger" loading={revoking} disabled={!revokeReason.trim()} onclick={() => void confirmRevoke()}>
			Cabut dokumen
		</Button>
	{/snippet}
</Dialog>
