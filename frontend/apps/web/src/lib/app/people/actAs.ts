import type { ManagedUser } from "@edutren/api-client";

/** Most visits are one of these; the first is already chosen. */
export const REASONS = [
	"Membantu pengguna yang mengalami kendala",
	"Memeriksa tampilan dan data yang dilihat pengguna",
	"Menindaklanjuti laporan kesalahan",
] as const;

/**
 * Which of these accounts an administrator can open, and when none, why not. Accounts that hold
 * an administrator role are left out, as on the server (`CANNOT_IMPERSONATE_ADMIN`).
 */
export function accountsToOpen(
	accounts: ManagedUser[],
	ownUserId: string | null,
): { open: ManagedUser[]; reason: string | null } {
	const admins = new Set(
		accounts
			.filter((account) => account.role_code.toUpperCase().includes("ADMIN"))
			.map((account) => account.user_id),
	);
	const open = accounts.filter(
		(account) =>
			account.is_active &&
			account.user_id !== ownUserId &&
			!admins.has(account.user_id),
	);
	if (open.length > 0 || accounts.length === 0) return { open, reason: null };
	if (accounts.every((account) => account.user_id === ownUserId))
		return { open, reason: "Ini akun Anda sendiri." };
	if (accounts.some((account) => !account.is_active))
		return {
			open,
			reason:
				"Akun ini belum diaktifkan pemiliknya. Kirim ulang undangannya dari halaman Pengguna.",
		};
	return {
		open,
		reason: "Akun admin tidak dapat dibuka admin lain.",
	};
}
