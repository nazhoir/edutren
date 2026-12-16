import { z } from "zod";

export const loginSchema = z.object({
	identifier: z.string().min(3, "Masukkan Email atau Nomor HP yang valid."),
	password: z.string().min(8, "Kata sandi minimal 8 karakter."),
});

export const setupSchema = z.object({
	full_name: z.string().min(2, "Nama lengkap minimal 2 karakter."),
	nik: z.string().regex(/^\d{16}$/, "NIK harus 16 digit angka."),
	email: z.string().email("Format email tidak valid."),
	password: z.string().min(8, "Kata sandi minimal 8 karakter."),
});

export const activationSchema = z
	.object({
		password: z.string().min(8, "Kata sandi minimal 8 karakter."),
		confirm: z.string(),
	})
	.refine((d) => d.password === d.confirm, {
		message: "Ulangi kata sandi dengan tepat.",
		path: ["confirm"],
	});

export const inviteUserSchema = z.object({
	full_name: z.string().min(2, "Nama lengkap minimal 2 karakter."),
	nik: z.string().regex(/^\d{16}$/, "NIK harus 16 digit angka."),
	email: z.string().email("Format email tidak valid."),
	role_code: z.string().min(1, "Pilih peran."),
});

export const createFoundationSchema = z.object({
	code: z
		.string()
		.min(2, "Kode Yayasan minimal 2 karakter.")
		.max(32, "Kode Yayasan maksimal 32 karakter."),
	name: z.string().min(3, "Nama Yayasan minimal 3 karakter."),
	address: z.string().optional(),
	postren_token: z.string().min(8, "Token dari Postren wajib diisi."),
});

export const createInstitutionSchema = z.object({
	code: z
		.string()
		.min(2, "Kode Lembaga minimal 2 karakter.")
		.max(32, "Kode Lembaga maksimal 32 karakter."),
	name: z.string().min(3, "Nama Lembaga minimal 3 karakter."),
	category: z.enum(["FORMAL", "PESANTREN", "DINIYAH", "NON_FORMAL", "HIGHER_ED"]),
	sub_type: z.string().optional(),
	reg_number: z.string().optional(),
	npsn: z.string().regex(/^[A-Z0-9]{6,20}$/, "NPSN 6-20 karakter huruf besar/angka.").optional(),
	nsm: z.string().regex(/^[A-Z0-9]{6,20}$/, "NSM 6-20 karakter huruf besar/angka.").optional(),
	nspp: z.string().regex(/^[A-Z0-9]{6,20}$/, "NSPP 6-20 karakter huruf besar/angka.").optional(),
	nsmd: z.string().regex(/^[A-Z0-9]{6,20}$/, "NSMD 6-20 karakter huruf besar/angka.").optional(),
	diniyah_type: z.enum(["PDF", "MDT", "SPM"]).optional(),
	parent_institution_id: z.string().uuid("Pilih pondok pesantren induk.").optional(),
	calendar: z.enum(["MASEHI", "HIJRI"]).optional(),
	governance_mode: z.enum(["MANAGED", "AFFILIATED"]).optional(),
	postren_token: z.string().optional(),
	yayasan_token: z.string().optional(),
	capabilities: z.array(z.string()).optional(),
});

export const updateDomainSchema = z.object({
	mode: z.enum(["SINGLE", "SUBDOMAIN"]),
	domain: z
		.string()
		.trim()
		.min(3, "Domain wajib diisi, mis. erp.sekolah.sch.id.")
		.max(253, "Domain maksimal 253 karakter."),
	modules: z
		.array(
			z.object({
				module_code: z.string().min(1),
				subdomain: z
					.string()
					.trim()
					.regex(
						/^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$/i,
						"Subdomain hanya huruf, angka, dan tanda hubung.",
					),
			}),
		)
		.optional(),
	groups: z
		.array(
			z.object({
				group_code: z.string().min(1),
				subdomain: z
					.string()
					.trim()
					.regex(
						/^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$/i,
						"Subdomain hanya huruf, angka, dan tanda hubung.",
					),
			}),
		)
		.optional(),
});

export type LoginInput = z.infer<typeof loginSchema>;
export type RegisterInput = z.infer<typeof setupSchema>;
export type SetupInput = z.infer<typeof setupSchema>;
export type ActivationInput = z.infer<typeof activationSchema>;
export type InviteUserInput = z.infer<typeof inviteUserSchema>;
export type CreateFoundationInput = z.infer<typeof createFoundationSchema>;
export type CreateInstitutionInput = z.infer<typeof createInstitutionSchema>;
