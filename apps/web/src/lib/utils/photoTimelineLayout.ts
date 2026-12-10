import type { Photo, PhotoMapPin } from '../types/media';
import type { StorageRootView } from '../types/storage';

/**
 * Checks whether a host file path resides under a ReadOnly / ReadOnlyLocked storage root
 * (longest-prefix match across enrolled roots) so destructive batch/edit buttons disable cleanly.
 */
export function isPathOnReadOnlyRoot(filePath: string, roots: StorageRootView[]): boolean {
	if (!filePath || roots.length === 0) return false;
	const norm = (p: string) =>
		p
			.replace(/^\\\\\?\\/, '')
			.replace(/\\/g, '/')
			.replace(/\/+$/, '')
			.toLowerCase();
	const target = norm(filePath);
	let bestLen = -1;
	let bestRo = false;
	for (const r of roots) {
		const rp = norm(r.canonical_host_path || '');
		if (!rp) continue;
		if (target === rp || target.startsWith(`${rp}/`)) {
			if (rp.length > bestLen) {
				bestLen = rp.length;
				bestRo = r.access_mode === 'ReadOnly' || r.status === 'ReadOnlyLocked';
			}
		}
	}
	return bestRo;
}

export interface TimelineDayHeader {
	key: string;
	monthKey: string;
	year: number;
	label: string;
	count: number;
	top: number;
}

export type TimelineVirtualRow =
	| {
			kind: 'header';
			id: string;
			key: string;
			label: string;
			count: number;
			top: number;
			height: number;
	  }
	| {
			kind: 'items';
			id: string;
			items: Photo[];
			top: number;
			height: number;
	  };

export interface TimelineVirtualLayout {
	rows: TimelineVirtualRow[];
	totalHeight: number;
	dayStarts: TimelineDayHeader[];
}

export type MapClusterItem =
	| {
			kind: 'single';
			pin: PhotoMapPin;
			px: number;
			py: number;
	  }
	| {
			kind: 'cluster';
			count: number;
			lat: number;
			lon: number;
			px: number;
			py: number;
			pins: PhotoMapPin[];
	  };

/**
 * Normalizes EXIF (`YYYY:MM:DD HH:MM:SS`) or ISO-8601 photo timestamps into `YYYY-MM-DD`.
 */
export function normalizePhotoDateKey(dateTaken?: string | null): string {
	const raw = (dateTaken || '').trim();
	if (raw.length >= 10) {
		const norm = raw.slice(0, 10).replace(/:/g, '-');
		if (/^\d{4}-\d{2}-\d{2}$/.test(norm)) {
			return norm;
		}
	}
	return '1970-01-01';
}

export function normalizePhotoSortKey(dateTaken?: string | null): string {
	const raw = (dateTaken || '').trim();
	if (raw.length >= 19) {
		return raw.slice(0, 10).replace(/:/g, '-') + 'T' + raw.slice(11, 19);
	}
	return normalizePhotoDateKey(dateTaken) + 'T00:00:00';
}

export function formatPhotoDayLabel(dayKey: string): string {
	if (dayKey === '1970-01-01') return 'Undated Photos';
	const [y, m, d] = dayKey.split('-').map(Number);
	if (!y || !m || !d) return dayKey;
	const dt = new Date(Date.UTC(y, m - 1, d));
	return dt.toLocaleDateString('en-US', {
		timeZone: 'UTC',
		year: 'numeric',
		month: 'short',
		day: 'numeric'
	});
}

/**
 * Computes fixed-coordinate virtual rows (day headers + responsive photo rows)
 * so 5,000+ photos render only the visible viewport slice cleanly at 60fps.
 */
export function buildTimelineVirtualRows(
	photos: Photo[],
	columns: number,
	rowHeight = 192,
	headerHeight = 40
): TimelineVirtualLayout {
	const cols = Math.max(1, columns);
	const sorted = [...photos].sort((a, b) => {
		const ka = normalizePhotoSortKey(a.date_taken);
		const kb = normalizePhotoSortKey(b.date_taken);
		return kb.localeCompare(ka) || a.id.localeCompare(b.id);
	});

	const groups: { key: string; photos: Photo[] }[] = [];
	for (const photo of sorted) {
		const key = normalizePhotoDateKey(photo.date_taken);
		const prev = groups[groups.length - 1];
		if (prev && prev.key === key) {
			prev.photos.push(photo);
		} else {
			groups.push({ key, photos: [photo] });
		}
	}

	const rows: TimelineVirtualRow[] = [];
	const dayStarts: TimelineDayHeader[] = [];
	let top = 0;

	for (const group of groups) {
		const label = formatPhotoDayLabel(group.key);
		const year = Number(group.key.slice(0, 4)) || 1970;
		const monthKey = group.key.slice(0, 7);
		dayStarts.push({
			key: group.key,
			monthKey,
			year,
			label,
			count: group.photos.length,
			top
		});
		rows.push({
			kind: 'header',
			id: `hdr-${group.key}`,
			key: group.key,
			label,
			count: group.photos.length,
			top,
			height: headerHeight
		});
		top += headerHeight;

		for (let i = 0; i < group.photos.length; i += cols) {
			rows.push({
				kind: 'items',
				id: `row-${group.key}-${i}`,
				items: group.photos.slice(i, i + cols),
				top,
				height: rowHeight
			});
			top += rowHeight;
		}
	}

	return { rows, totalHeight: top, dayStarts };
}

/**
 * Binary-searches virtual timeline rows overlapping `[scrollTop - overscanPx, scrollTop + viewportHeight + overscanPx]`.
 */
export function sliceVisibleRows(
	rows: TimelineVirtualRow[],
	scrollTop: number,
	viewportHeight: number,
	overscanPx = 320
): TimelineVirtualRow[] {
	if (rows.length === 0) return [];
	const minY = Math.max(0, scrollTop - overscanPx);
	const maxY = Math.max(viewportHeight, scrollTop + viewportHeight + overscanPx);

	let lo = 0;
	let hi = rows.length - 1;
	while (lo < hi) {
		const mid = (lo + hi) >> 1;
		const r = rows[mid];
		if (r.top + r.height < minY) lo = mid + 1;
		else hi = mid;
	}

	const out: TimelineVirtualRow[] = [];
	for (let i = lo; i < rows.length; i++) {
		const r = rows[i];
		if (r.top > maxY) break;
		out.push(r);
	}
	return out;
}

/**
 * Projects decimal lat/lon onto screen pixels using standard Web Mercator projection.
 */
export function projectLatLonToPixel(
	lat: number,
	lon: number,
	centerLat: number,
	centerLon: number,
	zoom: number,
	viewWidth: number,
	viewHeight: number
): { px: number; py: number } {
	const worldSize = 256 * Math.pow(2, zoom);
	const projectX = (ln: number) => ((ln + 180) / 360) * worldSize;
	const projectY = (lt: number) => {
		const clamped = Math.max(-85, Math.min(85, lt));
		const rad = (clamped * Math.PI) / 180;
		const mercN = Math.log(Math.tan(Math.PI / 4 + rad / 2));
		return worldSize / 2 - (worldSize * mercN) / (2 * Math.PI);
	};

	const cx = projectX(centerLon);
	const cy = projectY(centerLat);
	return {
		px: viewWidth / 2 + (projectX(lon) - cx),
		py: viewHeight / 2 + (projectY(lat) - cy)
	};
}

/**
 * Spatially clusters geotagged pins into screen cells so dense photo sets stay clear at low zoom.
 */
export function clusterMapPins(
	pins: PhotoMapPin[],
	zoom: number,
	viewWidth: number,
	viewHeight: number,
	centerLat: number,
	centerLon: number,
	cellPx = 44
): MapClusterItem[] {
	const buckets = new Map<string, { pins: PhotoMapPin[]; sumPx: number; sumPy: number; sumLat: number; sumLon: number }>();

	for (const pin of pins) {
		const { px, py } = projectLatLonToPixel(
			pin.lat,
			pin.lon,
			centerLat,
			centerLon,
			zoom,
			viewWidth,
			viewHeight
		);
		if (px < -48 || py < -48 || px > viewWidth + 48 || py > viewHeight + 48) {
			continue;
		}
		const gx = Math.floor(px / cellPx);
		const gy = Math.floor(py / cellPx);
		const key = `${gx}:${gy}`;
		const entry = buckets.get(key);
		if (entry) {
			entry.pins.push(pin);
			entry.sumPx += px;
			entry.sumPy += py;
			entry.sumLat += pin.lat;
			entry.sumLon += pin.lon;
		} else {
			buckets.set(key, {
				pins: [pin],
				sumPx: px,
				sumPy: py,
				sumLat: pin.lat,
				sumLon: pin.lon
			});
		}
	}

	const result: MapClusterItem[] = [];
	for (const entry of buckets.values()) {
		const n = entry.pins.length;
		if (n === 1) {
			result.push({
				kind: 'single',
				pin: entry.pins[0],
				px: entry.sumPx,
				py: entry.sumPy
			});
		} else {
			result.push({
				kind: 'cluster',
				count: n,
				lat: entry.sumLat / n,
				lon: entry.sumLon / n,
				px: entry.sumPx / n,
				py: entry.sumPy / n,
				pins: entry.pins
			});
		}
	}
	return result;
}
