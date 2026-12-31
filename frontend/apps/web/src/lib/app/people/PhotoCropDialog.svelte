<script lang="ts">
// Choose the part of a picture that becomes the profile photo: drag, zoom, save.
import Button from "../../shared/ui/Button.svelte";
import Banner from "../../shared/ui/Banner.svelte";
import Dialog from "../../shared/ui/Dialog.svelte";
import {
	type Crop,
	clampCrop,
	dragCrop,
	firstCrop,
	MAX_ZOOM,
	PHOTO_SIDE,
	sourceSquare,
} from "./photoCrop";

interface Props {
	picture: ImageBitmap | null;
	/** Stores the photo; an error it throws is shown here. */
	onSave: (dataUrl: string) => Promise<void>;
	onClose: () => void;
}

const { picture, onSave, onClose }: Props = $props();
const uid = $props.id();
const PREVIEW = 576;
/** One press of an arrow key, in preview pixels. */
const STEP = 12;

let canvas = $state<HTMLCanvasElement | null>(null);
let crop = $state<Crop>({ zoom: 1, x: 0.5, y: 0.5 });
let saving = $state(false);
let error = $state<string | null>(null);
let last: { x: number; y: number } | null = null;

$effect(() => {
	if (!picture) return;
	crop = firstCrop(picture);
	error = null;
});

$effect(() => {
	if (canvas && picture) draw(canvas, picture, crop, PREVIEW);
});

function draw(target: HTMLCanvasElement, from: ImageBitmap, part: Crop, side: number) {
	target.width = side;
	target.height = side;
	const context = target.getContext("2d");
	if (!context) return;
	const source = sourceSquare(part, from);
	// JPEG has no transparency; without this a cut-out picture gets a black background.
	context.fillStyle = "#ffffff";
	context.fillRect(0, 0, side, side);
	context.imageSmoothingQuality = "high";
	context.drawImage(from, source.x, source.y, source.side, source.side, 0, 0, side, side);
}

function move(dx: number, dy: number) {
	if (picture && canvas) crop = dragCrop(crop, picture, dx, dy, canvas.clientWidth);
}

function zoomTo(zoom: number) {
	if (picture) crop = clampCrop({ ...crop, zoom }, picture);
}

function onPointerDown(event: PointerEvent) {
	(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
	last = { x: event.clientX, y: event.clientY };
}

function onPointerMove(event: PointerEvent) {
	if (!last) return;
	move(event.clientX - last.x, event.clientY - last.y);
	last = { x: event.clientX, y: event.clientY };
}

function onKey(event: KeyboardEvent) {
	const steps: Record<string, [number, number]> = {
		ArrowLeft: [STEP, 0],
		ArrowRight: [-STEP, 0],
		ArrowUp: [0, STEP],
		ArrowDown: [0, -STEP],
	};
	const step = steps[event.key];
	if (!step) return;
	event.preventDefault();
	move(...step);
}

async function save() {
	if (!picture) return;
	saving = true;
	error = null;
	try {
		const target = document.createElement("canvas");
		draw(target, picture, crop, PHOTO_SIDE);
		await onSave(target.toDataURL("image/jpeg", 0.88));
	} catch (cause) {
		error = cause instanceof Error ? cause.message : "Foto gagal disimpan. Coba lagi.";
	} finally {
		saving = false;
	}
}
</script>

<Dialog open={!!picture} title="Atur foto profil" size="sm" onClose={() => !saving && onClose()}>
	{#if error}<div class="mb-3"><Banner tone="danger">{error}</Banner></div>{/if}
	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
	<div
		class="relative mx-auto aspect-square w-full max-w-72 cursor-grab touch-none overflow-hidden rounded-lg bg-slate-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-700 active:cursor-grabbing"
		role="application"
		aria-label="Posisi foto. Geser foto, atau pakai tombol panah."
		tabindex="0"
		onpointerdown={onPointerDown}
		onpointermove={onPointerMove}
		onpointerup={() => (last = null)}
		onpointercancel={() => (last = null)}
		onkeydown={onKey}
	>
		<canvas bind:this={canvas} class="size-full"></canvas>
		<div class="pointer-events-none absolute inset-0 rounded-full shadow-[0_0_0_999px_rgb(15_23_42/0.45)] ring-2 ring-white"></div>
	</div>
	<label for="{uid}-zoom" class="mx-auto mt-4 block max-w-72 text-sm font-medium text-slate-800">
		Perbesar
		<input
			id="{uid}-zoom"
			type="range"
			min="1"
			max={MAX_ZOOM}
			step="0.05"
			value={crop.zoom}
			oninput={(event) => zoomTo(Number(event.currentTarget.value))}
			class="mt-1 block h-8 w-full accent-teal-700"
		/>
	</label>
	<p class="mx-auto mt-1 max-w-72 text-xs text-slate-500">Geser foto agar wajah berada di dalam lingkaran.</p>
	{#snippet footer()}
		<Button disabled={saving} onclick={onClose}>Batal</Button>
		<Button variant="primary" loading={saving} onclick={() => void save()}>Simpan foto</Button>
	{/snippet}
</Dialog>
