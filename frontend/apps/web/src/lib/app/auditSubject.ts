import { moduleByCode, viewForTable } from "../shared/modules/registry";

/** Core tables have no module screen, so their names are written here. */
const CORE_LABELS: Record<string, string> = {
	core_users: "Pengguna",
	core_refresh_tokens: "Sesi masuk",
	core_foundations: "Yayasan",
	core_institutions: "Lembaga",
	core_persons: "Data orang",
	core_user_roles: "Peran pengguna",
	core_domain_bindings: "Domain",
};

/**
 * What an audit row is about. The gateway writes `api:<module>` for every write it
 * passes on; the modules themselves write the name of the table they changed.
 */
export function auditSubject(entityTable: unknown): {
	module: string;
	moduleLabel: string;
	data: string | null;
} {
	const name = String(entityTable ?? "");
	if (name.startsWith("api:")) {
		const code = name.slice(4);
		const label = moduleByCode(code)?.label;
		return {
			module: label ? code : "core",
			moduleLabel: label ?? "Inti",
			data: null,
		};
	}
	const table = name.split(".").pop() ?? name;
	const target = viewForTable(table);
	if (target)
		return {
			module: target.module.code,
			moduleLabel: target.module.label,
			data: target.view.label,
		};
	return {
		module: "core",
		moduleLabel: "Inti",
		data: CORE_LABELS[table] ?? null,
	};
}
