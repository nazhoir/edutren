<script lang="ts">
// An avatar that shows the person's profile photo once it is known.
import Avatar from "../../shared/ui/Avatar.svelte";
import { photoOf, wantPhoto } from "./photos.svelte";

interface Props {
	name: string;
	personId: string | null | undefined;
	size?: "sm" | "md" | "lg";
}

const { name, personId, size = "md" }: Props = $props();

$effect(() => wantPhoto(personId));
</script>

<Avatar {name} {size} src={photoOf(personId)} />
