<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import Input from '$lib/components/Input.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import { api } from '$lib/api/client';
	import { toast } from '$lib/stores/toast.svelte';
	import {
		CLOUD_PROVIDER_TABS,
		deriveR2EndpointPreview,
		validateAndBuildCloudCredentials,
		type CloudAccessMode,
		type CloudProbeResult,
		type CloudProviderKind,
		type CloudStorageRootView
	} from './cloudRootUtils';

	interface Props {
		isOpen: boolean;
		onClose: () => void;
		onSuccess?: (created: CloudStorageRootView) => void;
	}

	let { isOpen, onClose, onSuccess }: Props = $props();

	let provider = $state<CloudProviderKind>('cloudflare_r2');
	let displayName = $state('');
	let accessMode = $state<CloudAccessMode>('ReadWrite');
	let rootPrefix = $state('/');

	let accountId = $state('');
	let bucket = $state('');
	let region = $state('us-east-1');
	let endpoint = $state('');
	let bucketId = $state('');
	let keyId = $state('');
	let secretKey = $state('');
	let username = $state('');
	let password = $state('');

	let showSecret = $state(false);
	let probeBeforeSave = $state(true);
	let isProbing = $state(false);
	let isSubmitting = $state(false);
	let errorMessage = $state<string | null>(null);
	let probeResult = $state<CloudProbeResult | null>(null);

	let r2PreviewUrl = $derived(deriveR2EndpointPreview(accountId, endpoint));

	$effect(() => {
		if (isOpen) {
			errorMessage = null;
		}
	});

	function selectProvider(next: CloudProviderKind) {
		provider = next;
		errorMessage = null;
		probeResult = null;
	}

	function resetForm() {
		displayName = '';
		accessMode = 'ReadWrite';
		rootPrefix = '/';
		accountId = '';
		bucket = '';
		region = 'us-east-1';
		endpoint = '';
		bucketId = '';
		keyId = '';
		secretKey = '';
		username = '';
		password = '';
		showSecret = false;
		probeResult = null;
		errorMessage = null;
	}

	function buildPayload() {
		return validateAndBuildCloudCredentials({
			provider,
			displayName,
			accessMode,
			rootPrefix,
			accountId,
			bucket,
			region,
			endpoint,
			bucketId,
			keyId,
			secretKey,
			username,
			password
		});
	}

	async function handleLiveProbe() {
		errorMessage = null;
		probeResult = null;
		const built = buildPayload();
		if (built.error || !built.credentials) {
			errorMessage = built.error ?? 'Invalid cloud storage configuration';
			return;
		}

		isProbing = true;
		try {
			const res = await api.post<CloudProbeResult>('/api/v1/storage/cloud-roots/probe', {
				name: displayName.trim() || undefined,
				access_mode: accessMode,
				credentials: built.credentials
			});
			probeResult = res;
			if (res.reachable) {
				toast.success('Cloud Connectivity Verified', res.message);
			} else {
				toast.warning('Cloud Probe Offline', res.message);
			}
		} catch (err: any) {
			errorMessage = err?.message || 'Unable to execute live connectivity probe';
		} finally {
			isProbing = false;
		}
	}

	async function handleSubmit(e: Event) {
		e.preventDefault();
		errorMessage = null;

		const cleanName = displayName.trim();
		if (!cleanName) {
			errorMessage = 'Enter a display name for this cloud bucket or share.';
			return;
		}
		const built = buildPayload();
		if (built.error || !built.credentials) {
			errorMessage = built.error ?? 'Invalid cloud storage configuration';
			return;
		}

		isSubmitting = true;
		try {
			const created = await api.post<CloudStorageRootView>('/api/v1/storage/cloud-roots', {
				name: cleanName,
				access_mode: accessMode,
				probe_before_save: probeBeforeSave,
				credentials: built.credentials
			});
			toast.success(
				'Cloud Root Encrypted & Enrolled',
				`${created.name} saved in SQLite using host identity AEAD`
			);
			onSuccess?.(created);
			resetForm();
			onClose();
		} catch (err: any) {
			errorMessage = err?.message || 'Failed saving encrypted cloud bucket';
		} finally {
			isSubmitting = false;
		}
	}
</script>

{#if isOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200"
		role="dialog"
		aria-modal="true"
		aria-labelledby="add-cloud-bucket-title"
		use:focusTrap={{ onClose }}
		data-testid="add-cloud-bucket-modal"
	>
		<div class="relative w-full max-w-2xl rounded-2xl border border-edge bg-surface shadow-2xl overflow-hidden flex flex-col max-h-[92dvh]">
			<!-- Header -->
			<div class="flex items-center justify-between px-5 py-4 border-b border-edge bg-surface-elevated">
				<div class="flex items-center gap-3">
					<div class="w-10 h-10 rounded-xl bg-sky-500/10 border border-sky-500/25 flex items-center justify-center text-sky-400">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 15a4 4 0 004 4h9a5 5 0 10-.1-9.999 5.002 5.002 0 10-9.78 2.096A4.001 4.001 0 003 15z" />
						</svg>
					</div>
					<div>
						<h3 id="add-cloud-bucket-title" class="text-base sm:text-lg font-bold text-ink">
							Add Cloud Bucket (R2 / S3 / B2 / WebDAV)
						</h3>
						<p class="text-xs text-ink-muted">
							Native Apache OpenDAL mount — zero FUSE/rclone required, credentials encrypted at rest with host identity seed
						</p>
					</div>
				</div>
				<button
					type="button"
					class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-inset transition-colors"
					onclick={onClose}
					aria-label="Close add cloud bucket dialog"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<!-- Form -->
			<form onsubmit={handleSubmit} class="p-5 overflow-y-auto space-y-5">
				<!-- Provider Selector -->
				<div class="flex flex-col gap-2">
					<span class="text-xs font-semibold text-ink-secondary">Cloud / NAS Provider</span>
					<div class="grid grid-cols-2 sm:grid-cols-4 gap-2" role="tablist" aria-label="Cloud provider type">
						{#each CLOUD_PROVIDER_TABS as tab (tab.id)}
							<button
								type="button"
								role="tab"
								aria-selected={provider === tab.id}
								onclick={() => selectProvider(tab.id)}
								data-testid={`cloud-provider-tab-${tab.id}`}
								class="px-3 py-2.5 rounded-xl border text-left transition-all {provider === tab.id
									? 'border-accent bg-accent/15 text-ink shadow-sm'
									: 'border-edge bg-surface-inset text-ink-muted hover:text-ink hover:border-edge-strong'}"
							>
								<div class="text-xs font-bold">{tab.shortLabel}</div>
								<div class="text-[10px] opacity-80 truncate">{tab.label}</div>
							</button>
						{/each}
					</div>
					<p class="text-[11px] text-ink-muted">
						{CLOUD_PROVIDER_TABS.find((t) => t.id === provider)?.description}
					</p>
				</div>

				{#if errorMessage}
					<div class="p-3 rounded-xl border border-status-danger/30 bg-status-danger/10 text-xs text-status-danger" role="alert">
						{errorMessage}
					</div>
				{/if}

				{#if probeResult}
					<div
						class="p-3 rounded-xl border text-xs flex flex-col gap-1 {probeResult.reachable
							? 'border-emerald-500/30 bg-emerald-500/10 text-emerald-300'
							: 'border-amber-500/30 bg-amber-500/10 text-amber-300'}"
						data-testid="cloud-probe-banner"
					>
						<div class="flex items-center justify-between gap-2 font-semibold">
							<span>{probeResult.reachable ? 'Live Probe Connected' : 'Connectivity Probe Warning'}</span>
							<span class="font-mono text-[11px]">{probeResult.latency_ms} ms</span>
						</div>
						<p class="text-[11px] opacity-90">{probeResult.message}</p>
					</div>
				{/if}

				<!-- Common Identity & Prefix -->
				<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
					<Input
						label="Display Name"
						placeholder={provider === 'cloudflare_r2'
							? 'e.g. Cloudflare R2 Archive'
							: provider === 'web_dav'
								? 'e.g. Synology Home WebDAV'
								: 'e.g. Offsite Media Vault'}
						bind:value={displayName}
						required={true}
					/>
					<Input
						label="Virtual Root Prefix"
						placeholder="/ or /media"
						bind:value={rootPrefix}
					/>
				</div>

				<!-- Provider-specific fields -->
				{#if provider === 'cloudflare_r2'}
					<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
						<Input
							label="Cloudflare Account ID"
							placeholder="32-hex Cloudflare account ID"
							bind:value={accountId}
							required={!endpoint.trim()}
						/>
						<Input
							label="R2 Bucket Name"
							placeholder="e.g. umh-media-vault"
							bind:value={bucket}
							required={true}
						/>
					</div>
					<div class="text-[11px] text-ink-muted font-mono px-3 py-2 rounded-lg bg-surface-inset border border-edge truncate">
						Endpoint: {r2PreviewUrl}
					</div>
					<Input
						label="Custom Endpoint Override (Optional)"
						placeholder="Leave blank for standard <account_id>.r2.cloudflarestorage.com"
						bind:value={endpoint}
					/>
				{:else if provider === 's3'}
					<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
						<Input
							label="S3 Bucket Name"
							placeholder="e.g. home-cinema-s3"
							bind:value={bucket}
							required={true}
						/>
						<Input
							label="Region"
							placeholder="us-east-1"
							bind:value={region}
						/>
					</div>
					<Input
						label="Custom S3 Endpoint URL (MinIO / Wasabi / Garage)"
						placeholder="Leave blank for AWS S3 (or e.g. https://s3.local:9000)"
						bind:value={endpoint}
					/>
				{:else if provider === 'backblaze_b2'}
					<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
						<Input
							label="B2 Bucket Name"
							placeholder="e.g. umh-backblaze-archive"
							bind:value={bucket}
							required={true}
						/>
						<Input
							label="B2 S3-Compatible Endpoint URL"
							placeholder="https://s3.us-west-004.backblazeb2.com"
							bind:value={endpoint}
						/>
					</div>
					<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
						<Input
							label="Region (S3 Endpoint)"
							placeholder="e.g. us-west-004"
							bind:value={region}
						/>
						<Input
							label="Native B2 Bucket ID (Optional)"
							placeholder="Required only if S3 endpoint is blank"
							bind:value={bucketId}
						/>
					</div>
				{:else if provider === 'web_dav'}
					<Input
						label="WebDAV Endpoint URL"
						placeholder="https://nas.example.com/remote.php/dav/files/user"
						bind:value={endpoint}
						required={true}
					/>
					<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
						<Input
							label="Username (Optional)"
							placeholder="WebDAV username"
							bind:value={username}
						/>
						<div class="flex flex-col gap-1.5">
							<div class="flex items-center justify-between">
								<label for="cloud-webdav-password" class="text-xs font-semibold text-ink-secondary">
									Password / App Token
								</label>
								<button
									type="button"
									onclick={() => (showSecret = !showSecret)}
									class="text-[11px] text-accent hover:underline"
								>
									{showSecret ? 'Hide' : 'Show'}
								</button>
							</div>
							<input
								id="cloud-webdav-password"
								type={showSecret ? 'text' : 'password'}
								bind:value={password}
								placeholder="Encrypted with host seed in SQLite"
								class="w-full px-3.5 py-2.5 rounded-xl bg-surface-elevated border border-edge text-sm text-ink placeholder-ink-muted focus:outline-none focus:border-accent"
							/>
						</div>
					</div>
				{/if}

				{#if provider !== 'web_dav'}
					<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
						<Input
							label={provider === 'backblaze_b2' ? 'Application Key ID' : 'Access Key ID'}
							placeholder={provider === 'backblaze_b2' ? '004...' : 'Key ID'}
							bind:value={keyId}
							required={true}
						/>
						<div class="flex flex-col gap-1.5">
							<div class="flex items-center justify-between">
								<label for="cloud-secret-key" class="text-xs font-semibold text-ink-secondary">
									{provider === 'backblaze_b2' ? 'Application Key *' : 'Secret Access Key *'}
								</label>
								<button
									type="button"
									onclick={() => (showSecret = !showSecret)}
									class="text-[11px] text-accent hover:underline"
								>
									{showSecret ? 'Hide' : 'Show'}
								</button>
							</div>
							<input
								id="cloud-secret-key"
								type={showSecret ? 'text' : 'password'}
								bind:value={secretKey}
								required
								placeholder="Encrypted with host identity AEAD"
								class="w-full px-3.5 py-2.5 rounded-xl bg-surface-elevated border border-edge text-sm text-ink placeholder-ink-muted focus:outline-none focus:border-accent"
							/>
						</div>
					</div>
				{/if}

				<!-- Access Mode & Probe Policy -->
				<div class="flex flex-wrap items-center justify-between gap-4 p-3.5 rounded-xl bg-surface-inset border border-edge">
					<div class="flex items-center gap-3 text-xs">
						<span class="font-semibold text-ink-secondary">Access Mode:</span>
						<select
							bind:value={accessMode}
							aria-label="Cloud bucket access mode"
							class="px-2.5 py-1.5 rounded-lg bg-surface-elevated border border-edge text-xs text-ink focus:outline-none focus:border-accent"
						>
							<option value="ReadWrite">Read-Write</option>
							<option value="ReadOnly">Read-Only (Protected)</option>
						</select>
					</div>

					<label class="flex items-center gap-2 text-xs text-ink-secondary cursor-pointer">
						<input
							type="checkbox"
							bind:checked={probeBeforeSave}
							class="rounded border-edge bg-surface-elevated text-accent focus:ring-accent"
						/>
						<span>Run live OpenDAL probe when saving</span>
					</label>
				</div>

				<!-- Footer Actions -->
				<div class="flex flex-wrap items-center justify-between gap-3 pt-2 border-t border-edge">
					<Button
						type="button"
						variant="secondary"
						onclick={handleLiveProbe}
						loading={isProbing}
						data-testid="probe-cloud-bucket-btn"
					>
						<svg class="w-4 h-4 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 10V3L4 14h7v7l9-11h-7z" />
						</svg>
						Test Connectivity
					</Button>

					<div class="flex items-center gap-2">
						<Button type="button" variant="ghost" onclick={onClose}>
							Cancel
						</Button>
						<Button
							type="submit"
							variant="primary"
							loading={isSubmitting}
							data-testid="save-cloud-bucket-btn"
						>
							Encrypt &amp; Add Bucket
						</Button>
					</div>
				</div>
			</form>
		</div>
	</div>
{/if}
