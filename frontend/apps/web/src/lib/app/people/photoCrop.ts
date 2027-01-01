// Where a square of a picture is taken from. The picture always covers the whole square.

/** Side in pixels of the stored photo; sharp enough for a printed card. */
export const PHOTO_SIDE = 640;
export const MAX_ZOOM = 4;

export interface Crop {
	/** 1 shows as much as fits; larger comes closer. */
	zoom: number;
	/** Centre of the square, as a share of the picture's width and height. */
	x: number;
	y: number;
}

export interface Size {
	width: number;
	height: number;
}

const between = (value: number, low: number, high: number) =>
	Math.min(high, Math.max(low, value));

/** The same crop, moved so that the square stays inside the picture. */
export function clampCrop(crop: Crop, size: Size): Crop {
	const zoom = between(crop.zoom, 1, MAX_ZOOM);
	const side = Math.min(size.width, size.height) / zoom;
	const x = side / 2 / size.width;
	const y = side / 2 / size.height;
	return { zoom, x: between(crop.x, x, 1 - x), y: between(crop.y, y, 1 - y) };
}

/** Starts in the middle, or a little above it on a portrait picture, where the face is. */
export function firstCrop(size: Size): Crop {
	return clampCrop({ zoom: 1, x: 0.5, y: size.height > size.width ? 0.42 : 0.5 }, size);
}

/** The part of the picture inside the square, in its own pixels. */
export function sourceSquare(crop: Crop, size: Size): { x: number; y: number; side: number } {
	const { zoom, x, y } = clampCrop(crop, size);
	const side = Math.min(size.width, size.height) / zoom;
	return { x: x * size.width - side / 2, y: y * size.height - side / 2, side };
}

/** Moves the picture with a pointer that travelled `dx`, `dy` over a preview `shown` wide. */
export function dragCrop(crop: Crop, size: Size, dx: number, dy: number, shown: number): Crop {
	const scale = sourceSquare(crop, size).side / shown;
	return clampCrop(
		{ zoom: crop.zoom, x: crop.x - (dx * scale) / size.width, y: crop.y - (dy * scale) / size.height },
		size,
	);
}
