// May the active role import into a screen? The same rules as its "Tambah" button.

import type { FeatureAction } from "../../shared/core/permissions";
import { moduleByCode, type ViewConfig } from "../../shared/modules/index";
import { writeEndpointForTable } from "../adapter";
import { tableModule } from "../capabilities";
import { foundationManagedInContext, viewAllowedInContext } from "../liveNav";
import { importSpec } from "./columns";

export interface AccessSession {
	enabledModules: readonly string[];
	permissions: readonly string[];
	isSuperadmin: boolean;
	activeContext: {
		institution_category?: string | null;
		scope_type?: string | null;
		foundation_id?: string | null;
	} | null;
	featureAccess(
		module: string | undefined,
		table: string | undefined,
		action: FeatureAction,
	): boolean | undefined;
}

/** `null` = allowed; otherwise the reason to show. */
export function importBlocked(
	session: AccessSession,
	code: string,
	view: ViewConfig | undefined,
): string | null {
	const spec = importSpec(view);
	if (!view || !spec) return "Data ini belum bisa diimpor dari Excel.";
	const module = view.module ?? code;
	if (!spec.request && !writeEndpointForTable(view.table, module, "post")) {
		return "Data ini belum bisa diimpor dari Excel.";
	}
	const context = session.activeContext;
	if (
		!viewAllowedInContext(
			view,
			context?.institution_category,
			context?.scope_type,
		)
	) {
		return "Data ini tidak dipakai pada jenis lembaga Anda.";
	}
	const owner = tableModule(view.table) ?? module;
	if (!session.enabledModules.includes(owner)) {
		return `Modul ${moduleByCode(owner)?.label ?? owner} belum aktif pada ruang kerja ini.`;
	}
	if (
		foundationManagedInContext(
			view,
			context?.scope_type,
			context?.foundation_id,
		)
	) {
		return "Data dasar ini dikelola Yayasan. Impor dilakukan dari ruang kerja Yayasan.";
	}
	const permitted =
		session.isSuperadmin ||
		session.permissions.length === 0 ||
		session.permissions.includes("MANAGE");
	if (
		!permitted ||
		session.featureAccess(module, view.table, "create") === false
	) {
		return "Peran Anda tidak punya izin menambah data ini.";
	}
	return null;
}
