// T-233: pada domain modul/grup hanya anggota domain itu yang tampil di menu.
// Daftar kosong berarti Host tidak membatasi (domain ruang kerja biasa).
export function hostsModule(hostModules: string[] | undefined, code: string): boolean {
	return !hostModules?.length || hostModules.includes(code);
}
