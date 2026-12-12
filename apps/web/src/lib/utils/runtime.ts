export interface RuntimeVersionSource {
	release_version?: string | null;
	version?: string | null;
}

export type DeploymentModeKind = 'cloudflare-pages' | 'embedded';

export interface DeploymentModeInfo {
	kind: DeploymentModeKind;
	label: string;
	description: string;
}

export function getPackageVersionRaw(): string {
	return typeof __UMH_APP_VERSION__ !== 'undefined' && __UMH_APP_VERSION__.trim()
		? __UMH_APP_VERSION__.trim()
		: '1.0.0';
}

export function formatVersionTag(raw?: string | null): string {
	const cleaned = (raw ?? '').trim().replace(/^v+/i, '');
	const safe = cleaned || getPackageVersionRaw();
	return `v${safe}`;
}

export function getPackageVersionTag(): string {
	return formatVersionTag(getPackageVersionRaw());
}

/**
 * Resolves the UI version badge from live Hub `/api/v1/system/info` metadata
 * and build-time package metadata, preventing stale `v0.1.0` drift.
 */
export function resolveDisplayVersion(
	info?: RuntimeVersionSource | null,
	packageVersion = getPackageVersionRaw()
): string {
	const pkgClean = packageVersion.trim().replace(/^v+/i, '') || '1.0.0';
	const releaseVer = info?.release_version?.trim().replace(/^v+/i, '');
	if (releaseVer) {
		return `v${releaseVer}`;
	}
	const apiVer = info?.version?.trim().replace(/^v+/i, '');
	if (apiVer && apiVer !== '0.1.0') {
		return `v${apiVer}`;
	}
	return `v${pkgClean}`;
}

/**
 * Determines whether the SPA is executing from Cloudflare Pages / external edge origin
 * or directly from the embedded `umh-host` single binary.
 */
export function detectDeploymentMode(currentOrigin = '', apiBaseUrl = ''): DeploymentModeInfo {
	let currentHost = '';
	let normalizedOrigin = currentOrigin.trim().replace(/\/+$/, '');
	if (normalizedOrigin) {
		try {
			const parsed = new URL(normalizedOrigin);
			currentHost = parsed.hostname.toLowerCase();
			normalizedOrigin = parsed.origin;
		} catch {
			currentHost = normalizedOrigin.toLowerCase();
		}
	}

	let normalizedApiOrigin = '';
	const trimmedApi = apiBaseUrl.trim().replace(/\/+$/, '');
	if (trimmedApi) {
		try {
			normalizedApiOrigin = new URL(trimmedApi).origin;
		} catch {
			normalizedApiOrigin = '';
		}
	}

	const isCloudflareHost =
		currentHost.endsWith('.pages.dev') ||
		currentHost.endsWith('.workers.dev') ||
		currentHost.includes('cloudflare');

	const isLocalDevServer =
		(currentHost === 'localhost' || currentHost === '127.0.0.1') &&
		normalizedOrigin.endsWith(':5173');

	const isSplitExternalOrigin =
		Boolean(normalizedApiOrigin) &&
		Boolean(normalizedOrigin) &&
		normalizedApiOrigin !== normalizedOrigin &&
		!isLocalDevServer;

	if (isCloudflareHost || isSplitExternalOrigin) {
		return {
			kind: 'cloudflare-pages',
			label: 'Cloudflare Pages Edge SPA',
			description: normalizedApiOrigin
				? `Edge SPA served from ${normalizedOrigin || 'Cloudflare Pages'} → Hub API ${normalizedApiOrigin}`
				: `Edge SPA served from ${normalizedOrigin || 'Cloudflare Pages'}`
		};
	}

	return {
		kind: 'embedded',
		label: 'Single-Binary Embedded SPA',
		description: `Embedded single-binary UI served directly by umh-host${normalizedOrigin ? ` at ${normalizedOrigin}` : ''}`
	};
}
