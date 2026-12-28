// On a module/group domain only that domain's members show in the menu.
// An empty list means the Host does not limit (a regular workspace domain).
export function hostsModule(
	hostModules: string[] | undefined,
	code: string,
): boolean {
	return !hostModules?.length || hostModules.includes(code);
}
