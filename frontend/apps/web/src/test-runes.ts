// `bun test` preload: Svelte runes (`$state`, `$derived`, `$effect`) in
// `.svelte.ts` modules are normally transformed by the Svelte compiler. Pure logic tests (menus, routes)
// only need non-reactive counterparts so modules like the demo role map can be
// imported without a browser. Does not overwrite when already defined.
const g = globalThis as Record<string, unknown>;
const identity = <T>(value: T) => value;
g.$state ??= Object.assign(identity, { raw: identity, snapshot: identity });
g.$derived ??= Object.assign(identity, { by: <T>(fn: () => T) => fn() });
g.$effect ??= Object.assign(() => undefined, {
	pre: () => undefined,
	root: () => () => undefined,
	tracking: () => false,
});
