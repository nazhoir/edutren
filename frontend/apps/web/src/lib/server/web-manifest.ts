import { brandImageUrl, type HostBrand } from "../public";

const EDUTREN_ICONS = [
	{ src: "/icons/icon-192.png", sizes: "192x192", type: "image/png" },
	{ src: "/icons/icon-512.png", sizes: "512x512", type: "image/png" },
	{ src: "/favicon.svg", sizes: "any", type: "image/svg+xml" },
];

/** Home screen name limit used by Android and iOS before the text is cut. */
const SHORT_NAME = 12;

/** The leading whole words that fit; a single long word is cut. */
function shortName(name: string): string {
	if (name.length <= SHORT_NAME) return name;
	const cut = name.slice(0, SHORT_NAME + 1).lastIndexOf(" ");
	return name.slice(0, cut > 0 ? cut : SHORT_NAME);
}

/**
 * Web app manifest of the opened host. The institution's name and icon are used only when its
 * PWA order is paid (`brand.pwa`, decided by the license); otherwise the app is Edutren.
 */
export function webManifest(brand: HostBrand | null) {
	const own = brand?.pwa ? brand : null;
	const name = own?.display_name ?? "Edutren";
	return {
		id: "/",
		name,
		short_name: shortName(name),
		description: own
			? `Aplikasi ${name}`
			: "ERP pendidikan yang terpadu dan modern",
		lang: "id",
		start_url: "/",
		display: "standalone",
		background_color: own ? "#FFFFFF" : "#F6F5EF",
		theme_color: own?.primary_color ?? "#0B6B4E",
		// The dashboard only accepts 1024x1024 PNG icons.
		icons: own?.icon_path
			? [{ src: brandImageUrl(own.icon_path), sizes: "1024x1024", type: "image/png" }]
			: EDUTREN_ICONS,
	};
}

/** iOS reads the home screen icon from `apple-touch-icon`, not from the manifest. */
export function touchIconUrl(brand: HostBrand | null): string {
	return brand?.pwa && brand.icon_path
		? brandImageUrl(brand.icon_path)
		: "/icons/apple-touch-icon.png";
}
