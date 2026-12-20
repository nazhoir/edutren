// Preload `bun test`: rune Svelte (`$state`, `$derived`, `$effect`) di modul
// `.svelte.ts` biasanya diubah compiler Svelte. Uji logika murni (menu, rute)
// cukup memakai padanan non-reaktif supaya modul seperti peta peran demo dapat
// diimpor tanpa browser. Tidak menimpa bila sudah ada.
const g = globalThis as Record<string, unknown>;
const identity = <T>(value: T) => value;
g.$state ??= Object.assign(identity, { raw: identity, snapshot: identity });
g.$derived ??= Object.assign(identity, { by: <T>(fn: () => T) => fn() });
g.$effect ??= Object.assign(() => undefined, {
	pre: () => undefined,
	root: () => () => undefined,
	tracking: () => false,
});
