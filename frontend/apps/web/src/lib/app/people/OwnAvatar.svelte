<script lang="ts">
// The small avatar of the signed-in account in the page frame.
import { session } from "#lib";
import PersonAvatar from "./PersonAvatar.svelte";
import { ownPersonId } from "./photos.svelte";

interface Props {
	name: string;
}

const { name }: Props = $props();
let personId = $state<string | null>(null);

$effect(() => {
	if (!session.activeContext?.id) return;
	let current = true;
	void ownPersonId().then((id) => {
		if (current) personId = id;
	});
	return () => {
		current = false;
	};
});
</script>

<PersonAvatar {name} {personId} size="sm" />
