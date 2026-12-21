// Screens that replace the generic table for a module view (`custom`) or add a panel
// under a record's details (`detailPanel`). Loaded lazily so the module shell stays small.
// A view whose key is missing here falls back to the generic list (see `fallbackView`).
import type { Component } from "svelte";
import type { Row } from "../shared/core/index";
import type { ViewConfig } from "../shared/modules/types";

export interface CustomScreenProps {
	code: string;
	viewKey: string;
	portal?: boolean;
}

export interface DetailPanelProps {
	code: string;
	viewKey: string;
	row: Row;
}

type Loader<P extends Record<string, unknown>> = () => Promise<{
	default: Component<P>;
}>;

export const CUSTOM_SCREENS: Record<
	string,
	Loader<CustomScreenProps & Record<string, unknown>>
> = {
	"letters/editor": () => import("../letters/LetterEditor.svelte"),
	"id_cards/designer": () => import("../id-cards/CardDesigner.svelte"),
	"id_cards/print": () => import("../id-cards/CardPrintSheet.svelte"),
};

export const DETAIL_PANELS: Record<
	string,
	Loader<DetailPanelProps & Record<string, unknown>>
> = {
	"academic/report-card": () =>
		import("../report-cards/ReportCardPanel.svelte"),
	"letters/preview": () => import("../letters/LetterPrintPanel.svelte"),
	"id_cards/preview": () => import("../id-cards/CardPreviewPanel.svelte"),
};

export function customScreen(key: string | undefined) {
	return key ? CUSTOM_SCREENS[key] : undefined;
}

export function detailPanel(key: string | undefined) {
	return key ? DETAIL_PANELS[key] : undefined;
}

/**
 * Custom screens that summarise data (reports, recaps, dashboards, ledgers). Until the
 * dedicated screen exists, their fallback list stays read-only: adding or editing the raw
 * rows there would not match what the screen is for, and the entry screen of the same
 * table already offers the forms.
 */
export const SUMMARY_SCREENS: ReadonlySet<string> = new Set([
	"academic/khs",
	"accounting/reports",
	"attendance/recap",
	"boarding/occupancy",
	"boarding/tahfidz",
	"counseling/dashboard",
	"counseling/report",
	"courses/competency",
	"inventory/stock",
	"lppm/bkd",
	"pddikti/dashboard",
	"pos/report",
]);

/** True when the screen only summarises data (see `SUMMARY_SCREENS`). */
export function isSummaryScreen(
	view: Pick<ViewConfig, "custom" | "readonly">,
): boolean {
	return Boolean(
		view.readonly || (view.custom && SUMMARY_SCREENS.has(view.custom)),
	);
}

/**
 * The generic list shown for a custom view whose screen is not built yet.
 *
 * It takes the columns, form, and write rules of `twin`, the regular view of the same
 * table, and keeps the custom view's own name, menu place, and visibility. Create, edit,
 * and delete then follow the same role permissions and endpoint checks as the regular
 * view. The twin's own create route and button text are not taken. Summary screens stay
 * read-only.
 */
export function fallbackView(
	custom: ViewConfig,
	twin: ViewConfig | undefined,
): ViewConfig {
	const base = twin ?? custom;
	return {
		...base,
		key: custom.key,
		module: custom.module ?? base.module,
		dataModule: custom.dataModule ?? base.dataModule,
		label: custom.label,
		singular: custom.singular || base.singular,
		description: custom.description ?? base.description,
		icon: custom.icon ?? base.icon,
		group: custom.group ?? base.group,
		units: custom.units ?? base.units,
		scopes: custom.scopes ?? base.scopes,
		read: custom.read ?? base.read,
		// The twin's create route and button text belong to the twin screen (for
		// example employee onboarding); the fallback adds through its own form.
		createPath: custom.createPath,
		createLabel: custom.createLabel,
		hidden: custom.hidden,
		custom: undefined,
		readonly: isSummaryScreen(custom) || Boolean(base.readonly),
	};
}
