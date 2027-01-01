// The signed-in user's menu input, shared by the sidebar, the home pages, and the module home,
// so none of them offers a screen the others hide.
import { session } from "#lib";
import { canManageWorkspace } from "../../shared/core/permissions";
import type { LiveNavInput } from "./liveNav";
import { areaFor } from "./routes";

export function sessionNavInput(
	extra: Partial<LiveNavInput> = {},
): LiveNavInput {
	return {
		enabledModules: session.enabledModules,
		roleCode: session.activeContext?.role_code,
		isSuperadmin: session.isSuperadmin,
		institutionCategory: session.activeContext?.institution_category,
		scopeType: session.activeContext?.scope_type,
		permissions: session.permissions,
		featureGrants: session.featureGrants,
		serverModules: session.moduleUi,
		...extra,
	};
}

/** May the signed-in user run the workspace (users, modules, settings)? */
export function managesWorkspace(): boolean {
	return canManageWorkspace({
		isSuperadmin: session.isSuperadmin,
		roleCode: session.activeContext?.role_code,
		permissions: session.permissions,
	});
}

/** First breadcrumb: only those who run the workspace are "Admin". */
export function homeCrumb(): { label: string; href: string } {
	if (areaFor(session.workContext) === "store")
		return { label: "Toko", href: "/store" };
	if (areaFor(session.workContext) === "teacher")
		return { label: "Beranda", href: "/teacher" };
	return { label: managesWorkspace() ? "Admin" : "Beranda", href: "/" };
}
