import { describe, expect, it } from 'vitest';
import {
	detectDeploymentMode,
	formatVersionTag,
	getPackageVersionTag,
	resolveDisplayVersion
} from './runtime';

describe('Runtime Version & Deployment Mode Hygiene', () => {
	it('formats version badge from package metadata without stale v0.1.0 fallback', () => {
		expect(getPackageVersionTag()).toBe('v1.0.0');
		expect(formatVersionTag('1.0.0')).toBe('v1.0.0');
		expect(formatVersionTag('v1.2.3')).toBe('v1.2.3');
		expect(resolveDisplayVersion(null, '1.0.0')).toBe('v1.0.0');
	});

	it('prefers explicit API release_version or non-0.1.0 API version over package fallback', () => {
		expect(resolveDisplayVersion({ version: '0.1.0', release_version: '1.0.0' }, '1.0.0')).toBe('v1.0.0');
		expect(resolveDisplayVersion({ version: '0.1.0' }, '1.0.0')).toBe('v1.0.0');
		expect(resolveDisplayVersion({ version: '1.1.0' }, '1.0.0')).toBe('v1.1.0');
		expect(resolveDisplayVersion({ version: '1.0.0', release_version: '1.1.0-rc1' }, '1.0.0')).toBe(
			'v1.1.0-rc1'
		);
	});

	it('detects Cloudflare Pages Edge SPA on *.pages.dev and split-origin domains', () => {
		const pagesMode = detectDeploymentMode(
			'https://umh-dayatin.pages.dev',
			'https://daya.tail393c57.ts.net'
		);
		expect(pagesMode.kind).toBe('cloudflare-pages');
		expect(pagesMode.label).toBe('Cloudflare Pages Edge SPA');

		const splitCustomDomain = detectDeploymentMode(
			'https://media.example.com',
			'https://daya.tail393c57.ts.net'
		);
		expect(splitCustomDomain.kind).toBe('cloudflare-pages');
		expect(splitCustomDomain.label).toBe('Cloudflare Pages Edge SPA');
	});

	it('detects Single-Binary Embedded SPA when served directly by umh-host', () => {
		const localMode = detectDeploymentMode('http://127.0.0.1:8080', '');
		expect(localMode.kind).toBe('embedded');
		expect(localMode.label).toBe('Single-Binary Embedded SPA');

		const tailscaleDirect = detectDeploymentMode(
			'https://daya.tail393c57.ts.net',
			'https://daya.tail393c57.ts.net'
		);
		expect(tailscaleDirect.kind).toBe('embedded');
		expect(tailscaleDirect.label).toBe('Single-Binary Embedded SPA');
	});
});
