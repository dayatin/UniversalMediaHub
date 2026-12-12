/**
 * Cloud Storage Root Helpers & OpenDAL Provider Form Builders (Subphase 3.2.2)
 */

export type CloudProviderKind = 'cloudflare_r2' | 's3' | 'backblaze_b2' | 'web_dav';

export type CloudAccessMode = 'ReadWrite' | 'ReadOnly';

export type CloudCredentialsPayload =
	| {
			provider: 'cloudflare_r2';
			account_id: string;
			bucket: string;
			access_key_id: string;
			secret_access_key: string;
			endpoint_override: string | null;
			root: string;
	  }
	| {
			provider: 's3';
			bucket: string;
			region: string;
			endpoint: string | null;
			access_key_id: string;
			secret_access_key: string;
			root: string;
	  }
	| {
			provider: 'backblaze_b2';
			bucket: string;
			application_key_id: string;
			application_key: string;
			bucket_id: string | null;
			endpoint: string | null;
			region: string | null;
			root: string;
	  }
	| {
			provider: 'web_dav';
			endpoint: string;
			username: string | null;
			password: string | null;
			root: string;
	  };

export interface CloudStorageRootView {
	root_id: string;
	name: string;
	provider: CloudProviderKind | 'sftp';
	target_summary: string;
	root_prefix: string;
	credential_hint: string;
	access_mode: CloudAccessMode;
	status: string;
	created_at_epoch_secs: number;
	last_probed_at_epoch_secs: number | null;
	last_probe_latency_ms: number | null;
	last_probe_message: string | null;
	encrypted_at_rest: boolean;
}

export interface CloudProbeResult {
	reachable: boolean;
	provider: CloudProviderKind | 'sftp';
	target_summary: string;
	status: string;
	latency_ms: number;
	supports_streaming_reads: boolean;
	message: string;
}

export interface CloudBucketFormValues {
	provider: CloudProviderKind;
	displayName: string;
	accessMode: CloudAccessMode;
	rootPrefix: string;
	// R2 / S3 / B2 shared fields
	accountId: string;
	bucket: string;
	region: string;
	endpoint: string;
	bucketId: string;
	keyId: string;
	secretKey: string;
	// WebDAV fields
	username: string;
	password: string;
}

export const CLOUD_PROVIDER_TABS: ReadonlyArray<{
	id: CloudProviderKind;
	label: string;
	shortLabel: string;
	description: string;
}> = [
	{
		id: 'cloudflare_r2',
		label: 'Cloudflare R2',
		shortLabel: 'R2',
		description: '$0 egress S3-compatible object storage (10 GB Free Tier)'
	},
	{
		id: 's3',
		label: 'Amazon S3 / Compatible',
		shortLabel: 'S3',
		description: 'AWS S3, MinIO, Wasabi, Ceph RGW, or Garage'
	},
	{
		id: 'backblaze_b2',
		label: 'Backblaze B2',
		shortLabel: 'B2',
		description: 'B2 S3-compatible or native B2 Cloud Storage bucket'
	},
	{
		id: 'web_dav',
		label: 'WebDAV Share',
		shortLabel: 'WebDAV',
		description: 'Nextcloud, Synology DSM, ownCloud, or HTTPS WebDAV'
	}
];

export function formatProviderBadge(provider: string): string {
	switch (provider) {
		case 'cloudflare_r2':
			return 'Cloudflare R2';
		case 's3':
			return 'S3 Compatible';
		case 'backblaze_b2':
			return 'Backblaze B2';
		case 'web_dav':
			return 'WebDAV';
		case 'sftp':
			return 'SFTP';
		default:
			return provider;
	}
}

export function deriveR2EndpointPreview(accountId: string, endpointOverride: string): string {
	const override = endpointOverride.trim();
	if (override) return override;
	const acc = accountId.trim();
	return acc ? `https://${acc}.r2.cloudflarestorage.com` : 'https://<account_id>.r2.cloudflarestorage.com';
}

function isValidHttpUrl(raw: string): boolean {
	const lower = raw.trim().toLowerCase();
	return lower.startsWith('https://') || lower.startsWith('http://');
}

export function normalizeCloudPrefix(raw: string): string {
	const trimmed = raw.trim();
	if (!trimmed || trimmed === '/') return '/';
	return trimmed.startsWith('/') ? trimmed : `/${trimmed}`;
}

export function validateAndBuildCloudCredentials(
	form: CloudBucketFormValues
): { error: string; credentials?: undefined } | { error?: undefined; credentials: CloudCredentialsPayload } {
	const root = normalizeCloudPrefix(form.rootPrefix);

	switch (form.provider) {
		case 'cloudflare_r2': {
			const accountId = form.accountId.trim();
			const bucket = form.bucket.trim();
			const accessKeyId = form.keyId.trim();
			const secretAccessKey = form.secretKey;
			const endpointOverride = form.endpoint.trim() || null;

			if (!bucket || !accessKeyId || !secretAccessKey) {
				return { error: 'Cloudflare R2 requires Bucket Name, Access Key ID, and Secret Access Key.' };
			}
			if (!accountId && !endpointOverride) {
				return { error: 'Enter your Cloudflare Account ID (or a custom R2 endpoint override).' };
			}
			if (endpointOverride && !isValidHttpUrl(endpointOverride)) {
				return { error: 'R2 custom endpoint must start with https:// or http://.' };
			}
			return {
				credentials: {
					provider: 'cloudflare_r2',
					account_id: accountId,
					bucket,
					access_key_id: accessKeyId,
					secret_access_key: secretAccessKey,
					endpoint_override: endpointOverride,
					root
				}
			};
		}
		case 's3': {
			const bucket = form.bucket.trim();
			const region = form.region.trim() || 'us-east-1';
			const endpoint = form.endpoint.trim() || null;
			const accessKeyId = form.keyId.trim();
			const secretAccessKey = form.secretKey;

			if (!bucket || !accessKeyId || !secretAccessKey) {
				return { error: 'S3 requires Bucket Name, Access Key ID, and Secret Access Key.' };
			}
			if (endpoint && !isValidHttpUrl(endpoint)) {
				return { error: 'S3 endpoint URL must start with https:// or http://.' };
			}
			return {
				credentials: {
					provider: 's3',
					bucket,
					region,
					endpoint,
					access_key_id: accessKeyId,
					secret_access_key: secretAccessKey,
					root
				}
			};
		}
		case 'backblaze_b2': {
			const bucket = form.bucket.trim();
			const applicationKeyId = form.keyId.trim();
			const applicationKey = form.secretKey;
			const endpoint = form.endpoint.trim() || null;
			const bucketId = form.bucketId.trim() || null;
			const region = form.region.trim() || null;

			if (!bucket || !applicationKeyId || !applicationKey) {
				return { error: 'Backblaze B2 requires Bucket Name, Application Key ID, and Application Key.' };
			}
			if (!endpoint && !bucketId) {
				return { error: 'Backblaze B2 requires either an S3-compatible endpoint URL or a native Bucket ID.' };
			}
			if (endpoint && !isValidHttpUrl(endpoint)) {
				return { error: 'Backblaze B2 endpoint URL must start with https:// or http://.' };
			}
			return {
				credentials: {
					provider: 'backblaze_b2',
					bucket,
					application_key_id: applicationKeyId,
					application_key: applicationKey,
					bucket_id: bucketId,
					endpoint,
					region,
					root
				}
			};
		}
		case 'web_dav': {
			const endpoint = form.endpoint.trim();
			if (!endpoint || !isValidHttpUrl(endpoint)) {
				return { error: 'WebDAV requires a valid https:// or http:// endpoint URL.' };
			}
			return {
				credentials: {
					provider: 'web_dav',
					endpoint,
					username: form.username.trim() || null,
					password: form.password || null,
					root
				}
			};
		}
	}
}
