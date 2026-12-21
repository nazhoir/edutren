// Screens that replace the generic table for a module view (`custom`) or add a panel
// under a record's details (`detailPanel`). Loaded lazily so the module shell stays small.
// A view whose key is missing here falls back to the generic read-only list.
import type { Component } from "svelte";
import type { Row } from "../shared/core/index";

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

export const CUSTOM_SCREENS: Record<string, Loader<CustomScreenProps & Record<string, unknown>>> = {
	"letters/editor": () => import("../letters/LetterEditor.svelte"),
	"id_cards/designer": () => import("../id-cards/CardDesigner.svelte"),
	"id_cards/print": () => import("../id-cards/CardPrintSheet.svelte"),
};

export const DETAIL_PANELS: Record<string, Loader<DetailPanelProps & Record<string, unknown>>> = {
	"academic/report-card": () => import("../report-cards/ReportCardPanel.svelte"),
	"letters/preview": () => import("../letters/LetterPrintPanel.svelte"),
	"id_cards/preview": () => import("../id-cards/CardPreviewPanel.svelte"),
};

export function customScreen(key: string | undefined) {
	return key ? CUSTOM_SCREENS[key] : undefined;
}

export function detailPanel(key: string | undefined) {
	return key ? DETAIL_PANELS[key] : undefined;
}
