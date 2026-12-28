import type { ModuleUi } from "../types";
import { ADMIN } from "./common";

export const googleWorkspace: ModuleUi = {
	code: "google_workspace",
	label: "Google Workspace",
	icon: "mail",
	description:
		"Email Google siswa dan pegawai: buat sekaligus, atur ulang kata sandi, grup, dan penangguhan.",
	views: [
		{
			key: "akun",
			table: "gws_accounts",
			label: "Akun",
			singular: "Akun Google",
			icon: "mail",
			custom: "google_workspace/accounts",
			...ADMIN,
		},
		{
			key: "pengajuan",
			table: "gws_requests",
			label: "Pengajuan",
			singular: "Pengajuan",
			icon: "inbox",
			custom: "google_workspace/requests",
			...ADMIN,
		},
		{
			key: "grup",
			table: "gws_groups",
			label: "Grup dan unit",
			singular: "Grup",
			icon: "users",
			custom: "google_workspace/groups",
			...ADMIN,
		},
		{
			key: "lembaga",
			table: "gws_shares",
			label: "Lembaga",
			singular: "Izin lembaga",
			icon: "building",
			custom: "google_workspace/institutions",
			scopes: ["FOUNDATION"],
			...ADMIN,
		},
		{
			key: "koneksi",
			table: "gws_connections",
			label: "Koneksi dan pengaturan",
			singular: "Koneksi",
			icon: "settings",
			custom: "google_workspace/connection",
			...ADMIN,
		},
	],
};
