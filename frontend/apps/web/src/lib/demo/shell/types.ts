export interface NavLink {
	label: string;
	href: string;
	icon?: string;
	badge?: number;
	children?: NavLink[];
	exact?: boolean;
}

export interface NavSection {
	title?: string;
	links: NavLink[];
}
