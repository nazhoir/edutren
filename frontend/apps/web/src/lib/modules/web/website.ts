import type { ModuleUi } from "../types";

export const website: ModuleUi = {
	code: "website",
	label: "Website",
	icon: "globe",
	description:
		"Website lembaga: halaman, blok konten, domain kustom, dan status SSL.",
	views: [
		{
			key: "situs",
			table: "cms_websites",
			label: "Situs & Domain",
			singular: "Situs",
			icon: "globe",
			custom: "website/cms",
			detailPanel: "website/site-manager",
			columns: ["name", "slug", "custom_domain", "ssl_status", "status"],
			search: ["name", "slug", "custom_domain"],
			filters: ["status", "ssl_status"],
			read: "CONTENT_PUBLISH",
			write: "CONTENT_PUBLISH",
			fields: {
				theme: {
					kind: "select",
					options: [
						{ value: "tenang", label: "Tenang (teal)" },
						{ value: "klasik", label: "Klasik" },
						{ value: "kontras", label: "Kontras tinggi" },
					],
				},
			},
			children: [
				{
					table: "cms_pages",
					fk: "website_id",
					label: "Halaman",
					columns: ["title", "slug", "status", "published_at"],
					create: true,
				},
			],
		},
		{
			key: "halaman",
			table: "cms_pages",
			label: "Halaman",
			singular: "Halaman",
			icon: "file",
			columns: ["title", "slug", "website_id", "published_at", "status"],
			search: ["title", "slug"],
			filters: ["status", "website_id"],
			read: "CONTENT_PUBLISH",
			write: "CONTENT_PUBLISH",
			detailPanel: "website/page-builder",
			fields: {
				seo: {
					kind: "parts",
					label: "Tampilan di mesin pencari",
					parts: [
						{
							name: "title",
							label: "Judul di hasil pencarian",
							rows: 1,
							maxLength: 70,
							hint: "Kosongkan untuk memakai nama situs.",
						},
						{
							name: "description",
							label: "Ringkasan di hasil pencarian",
							rows: 2,
							maxLength: 160,
						},
					],
				},
			},
			children: [
				{
					table: "cms_page_blocks",
					fk: "page_id",
					label: "Blok",
					columns: ["position", "block_type"],
				},
			],
		},
		{
			key: "blok",
			table: "cms_page_blocks",
			label: "Blok",
			singular: "Blok",
			hidden: true,
			read: "CONTENT_PUBLISH",
			write: "CONTENT_PUBLISH",
			fields: {
				position: { label: "Urutan" },
				block_type: {
					kind: "select",
					options: [
						{ value: "hero", label: "Pembuka" },
						{ value: "text", label: "Teks" },
						{ value: "image", label: "Gambar" },
						{ value: "stats", label: "Angka penting" },
						{ value: "posts", label: "Pengantar berita" },
						{ value: "cta", label: "Ajakan" },
						{ value: "gallery", label: "Galeri" },
					],
				},
				content: {
					kind: "parts",
					label: "Isi blok",
					parts: [
						{ name: "title", label: "Judul", rows: 1 },
						{ name: "text", label: "Teks", rows: 4 },
					],
				},
			},
		},
	],
};
