<script lang="ts">
// The profile photo of one person with buttons to change or remove it.
import { session } from "#lib";
import Avatar from "../../shared/ui/Avatar.svelte";
import Button from "../../shared/ui/Button.svelte";
import Icon from "../../shared/ui/Icon.svelte";
import { confirmDialog } from "../../shared/ui/index";
import PhotoCropDialog from "./PhotoCropDialog.svelte";
import { photoOf, setPhoto, wantPhoto } from "./photos.svelte";

interface Props {
	personId: string;
	name: string;
	editable: boolean;
	/** The photo was changed or removed. */
	onChange?: () => void;
}

const { personId, name, editable, onChange }: Props = $props();
const uid = $props.id();
/** Phone cameras stay well below this; larger files can freeze the page. */
const MAX_PICTURE_BYTES = 25 * 1024 * 1024;

let picture = $state.raw<ImageBitmap | null>(null);
let busy = $state(false);
let error = $state<string | null>(null);
const url = $derived(photoOf(personId));

$effect(() => wantPhoto(personId));

async function choose(event: Event) {
	const input = event.currentTarget as HTMLInputElement;
	const file = input.files?.[0];
	input.value = "";
	if (!file) return;
	error = null;
	if (file.size > MAX_PICTURE_BYTES) {
		error = "Gambar terlalu besar. Pilih gambar di bawah 25 MB.";
		return;
	}
	busy = true;
	try {
		picture = await createImageBitmap(file);
	} catch {
		error = "Berkas ini tidak dapat dibaca sebagai gambar. Pilih foto JPG, PNG, atau WebP.";
	} finally {
		busy = false;
	}
}

function closePicture() {
	picture?.close();
	picture = null;
}

async function save(dataUrl: string) {
	const saved = await session.client.savePersonPhoto(personId, {
		mime_type: "image/jpeg",
		content_base64: dataUrl,
	});
	setPhoto(personId, saved.url);
	closePicture();
	onChange?.();
}

async function remove() {
	const sure = await confirmDialog({
		title: "Hapus foto profil?",
		message: `Foto ${name} dihapus dan diganti inisial nama.`,
		confirmLabel: "Hapus foto",
	});
	if (!sure) return;
	busy = true;
	error = null;
	try {
		await session.client.removePersonPhoto(personId);
		setPhoto(personId, null);
		onChange?.();
	} catch (cause) {
		error = cause instanceof Error ? cause.message : "Foto gagal dihapus. Coba lagi.";
	} finally {
		busy = false;
	}
}
</script>

<div>
	<div class="flex items-center gap-3">
		<Avatar {name} size="xl" src={url} />
		{#if editable}
			<div class="flex flex-wrap items-center gap-1.5">
				<input id="{uid}-file" type="file" accept="image/*" class="peer sr-only" disabled={busy} onchange={(event) => void choose(event)} />
				<label
					for="{uid}-file"
					class="inline-flex min-h-9 cursor-pointer items-center gap-1.5 rounded-md border border-slate-300 bg-white px-3 text-xs font-medium text-slate-800 peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-teal-700 hover:bg-slate-50"
				>
					<Icon name="camera" size={14} />
					{busy ? "Memproses…" : url ? "Ganti foto" : "Unggah foto"}
				</label>
				{#if url}
					<Button size="sm" variant="ghost" icon="trash" disabled={busy} onclick={() => void remove()}>Hapus</Button>
				{/if}
			</div>
		{/if}
	</div>
	{#if error}<p class="mt-2 text-xs text-rose-700" role="alert">{error}</p>{/if}
</div>

<PhotoCropDialog {picture} onSave={save} onClose={closePicture} />
