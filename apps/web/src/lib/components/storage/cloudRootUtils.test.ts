import { describe, expect, it } from 'vitest';
import {
	deriveR2EndpointPreview,
	formatProviderBadge,
	normalizeCloudPrefix,
	validateAndBuildCloudCredentials,
	type CloudBucketFormValues
} from './cloudRootUtils';

function baseForm(overrides: Partial<CloudBucketFormValues> = {}): CloudBucketFormValues {
	return {
		provider: 'cloudflare_r2',
		displayName: 'R2 Vault',
		accessMode: 'ReadWrite',
		rootPrefix: '/',
		accountId: '',
		bucket: '',
		region: 'us-east-1',
		endpoint: '',
		bucketId: '',
		keyId: '',
		secretKey: '',
		username: '',
		password: '',
		...overrides
	};
}

describe('cloudRootUtils', () => {
	it('derives Cloudflare R2 endpoint preview and builds R2 payload', () => {
		expect(deriveR2EndpointPreview('abc123', '')).toBe('https://abc123.r2.cloudflarestorage.com');
		expect(deriveR2EndpointPreview('abc123', 'https://custom.r2.local')).toBe('https://custom.r2.local');

		const res = validateAndBuildCloudCredentials(
			baseForm({
				provider: 'cloudflare_r2',
				accountId: '897778b27e2a5f47f3a13f79082ae68d',
				bucket: 'umh-media',
				keyId: 'R2KEY1234',
				secretKey: 'super-secret-value',
				rootPrefix: 'cinema/4k'
			})
		);

		expect(res.error).toBeUndefined();
		expect(res.credentials).toEqual({
			provider: 'cloudflare_r2',
			account_id: '897778b27e2a5f47f3a13f79082ae68d',
			bucket: 'umh-media',
			access_key_id: 'R2KEY1234',
			secret_access_key: 'super-secret-value',
			endpoint_override: null,
			root: '/cinema/4k'
		});
	});

	it('validates Backblaze B2 S3/native requirements and WebDAV URL scheme', () => {
		const missingEndpointOrId = validateAndBuildCloudCredentials(
			baseForm({
				provider: 'backblaze_b2',
				bucket: 'b2-vault',
				keyId: '004keyid',
				secretKey: 'appkey'
			})
		);
		expect(missingEndpointOrId.error).toMatch(/endpoint URL or a native Bucket ID/i);

		const b2Valid = validateAndBuildCloudCredentials(
			baseForm({
				provider: 'backblaze_b2',
				bucket: 'b2-vault',
				keyId: '004keyid',
				secretKey: 'appkey',
				endpoint: 'https://s3.us-west-004.backblazeb2.com',
				region: 'us-west-004'
			})
		);
		expect(b2Valid.credentials?.provider).toBe('backblaze_b2');

		const badWebdav = validateAndBuildCloudCredentials(
			baseForm({
				provider: 'web_dav',
				endpoint: 'ftp://nas.local/dav'
			})
		);
		expect(badWebdav.error).toMatch(/https:\/\/ or http:\/\//i);
	});

	it('normalizes root prefixes and formats provider labels', () => {
		expect(normalizeCloudPrefix('')).toBe('/');
		expect(normalizeCloudPrefix('media/photos')).toBe('/media/photos');
		expect(formatProviderBadge('cloudflare_r2')).toBe('Cloudflare R2');
		expect(formatProviderBadge('web_dav')).toBe('WebDAV');
	});
});
