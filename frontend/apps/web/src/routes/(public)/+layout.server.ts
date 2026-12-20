import { getHostSite, requestHost } from "../../lib/server/public-api";

// Ruang kerja pemilik Host dan modul publiknya; dipakai menu situs dan
// halaman yang hanya tampil saat modulnya aktif.
export async function load({ request, url, fetch }) {
	const host = requestHost(request, url);
	return { host, site: await getHostSite(fetch, host) };
}
