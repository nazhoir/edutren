import type { ModuleUi } from "../types";

export const blog: ModuleUi = {
	code: "blog",
	label: "Berita & Artikel",
	icon: "newspaper",
	description: "Berita sekolah dengan kategori, draf, terbit, dan arsip.",
	views: [
		{
			key: "artikel",
			table: "cms_blog_posts",
			label: "Artikel",
			singular: "Artikel",
			icon: "newspaper",
			columns: ["title", "category_id", "published_at", "status"],
			search: ["title", "excerpt"],
			filters: ["status", "category_id"],
			sort: { field: "created_at", dir: "desc" },
			form: [
				{
					title: "Artikel",
					fields: [
						"website_id",
						"category_id",
						"title",
						"slug",
						"excerpt",
						"body",
					],
				},
			],
			fields: {
				body: { kind: "richtext", rows: 12 },
				slug: {
					hint: "Terisi otomatis dari judul; huruf kecil dan tanda hubung.",
				},
			},
			read: "CONTENT_PUBLISH",
			write: "CONTENT_PUBLISH",
			deleteBlocked: (r) =>
				r.status !== "DRAFT"
					? "Hanya draf yang dapat dihapus; arsipkan artikel terbit."
					: null,
			createLabel: "Tulis artikel",
		},
		{
			key: "kategori",
			table: "cms_blog_categories",
			label: "Kategori",
			singular: "Kategori",
			icon: "tag",
			columns: ["name", "slug", "website_id"],
			read: "CONTENT_PUBLISH",
			write: "CONTENT_PUBLISH",
		},
	],
};
