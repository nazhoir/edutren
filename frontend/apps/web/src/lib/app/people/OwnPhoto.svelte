<script lang="ts">
// Your own profile photo. It belongs to your person record, so an account that is not linked to
// one is told how to get it.
import { session } from "#lib";
import Avatar from "../../shared/ui/Avatar.svelte";
import ProfilePhoto from "./ProfilePhoto.svelte";
import { ownPersonId } from "./photos.svelte";

const name = $derived(session.userName ?? "Pengguna");
let personId = $state<string | null>(null);
let asked = $state(false);

$effect(() => {
	void session.activeContext?.id;
	let current = true;
	void ownPersonId().then((id) => {
		if (!current) return;
		personId = id;
		asked = true;
	});
	return () => {
		current = false;
	};
});
</script>

{#if personId}
	<ProfilePhoto {personId} {name} editable />
{:else}
	<Avatar {name} size="xl" />
	{#if asked}
		<p class="mt-2 text-xs text-slate-500">
			Foto profil dapat diunggah setelah akun ini dihubungkan ke data orang. Minta admin menghubungkannya di menu Pengguna.
		</p>
	{/if}
{/if}
