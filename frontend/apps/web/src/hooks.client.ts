// Galat sisi klien tetap dicatat ke konsol (untuk diagnosis) tetapi pengguna
// hanya melihat pesan umum: pesan asli tidak boleh membocorkan detail internal.
export const handleError = ({
	error,
	status,
	message,
}: {
	error: unknown;
	status: number;
	message: string;
}) => {
	console.error(`[sveltekit] ${status} ${message}`, error);
	return { message: "Terjadi kesalahan di aplikasi. Muat ulang halaman atau hubungi admin." };
};
