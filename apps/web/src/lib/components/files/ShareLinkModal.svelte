<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import Input from '$lib/components/Input.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import { sharesApi } from '$lib/api/shares';
	import { toast } from '$lib/stores/toast.svelte';
	import type { FileItemView } from '$lib/types/files';
	import type { ShareLinkView } from '$lib/types/shares';

	interface Props {
		rootId: string | null;
		item: FileItemView | null;
		isOpen: boolean;
		onClose: () => void;
	}

	let { rootId, item, isOpen, onClose }: Props = $props();

	let links = $state<ShareLinkView[]>([]);
	let isLoading = $state(false);
	let isCreating = $state(false);
	let revokingId = $state<string | null>(null);
	let copiedToken = $state<string | null>(null);
	let error = $state<string | null>(null);

	let password = $state('');
	let expiryPreset = $state<string>('24');
	let maxDownloadsStr = $state('');
	let label = $state('');

	async function loadLinks(rId: string | null, targetItem: FileItemView | null) {
		isLoading = true;
		error = null;
		try {
			const res = await sharesApi.listShares(
				rId && targetItem ? { rootId: rId, path: targetItem.path } : {}
			);
			links = res;
		} catch (err: any) {
			error = err?.message || 'Failed to load share links';
		} finally {
			isLoading = false;
		}
	}

	$effect(() => {
		const open = isOpen;
		const rId = rootId;
		const targetItem = item;
		if (!open) {
			links = [];
			error = null;
			return;
		}
		password = '';
		expiryPreset = '24';
		maxDownloadsStr = '';
		label = '';
		copiedToken = null;
		void loadLinks(rId, targetItem);
	});

	async function handleCreate(e: Event) {
		e.preventDefault();
		if (!rootId || !item) return;

		isCreating = true;
		error = null;
		try {
			const parsedMax = parseInt(String(maxDownloadsStr ?? '').trim(), 10);
			const expiresHours = expiryPreset === 'never' ? null : parseInt(expiryPreset, 10);
			const created = await sharesApi.createShare({
				root_id: rootId,
				path: item.path,
				password: String(password ?? '').trim() || null,
				expires_in_hours: expiresHours && expiresHours > 0 ? expiresHours : null,
				max_downloads: !isNaN(parsedMax) && parsedMax > 0 ? parsedMax : null,
				label: String(label ?? '').trim() || null
			});
			links = [created, ...links];
			password = '';
			maxDownloadsStr = '';
			label = '';
			toast.success('Share Link Created', `Created share link for "${item.name}"`);
		} catch (err: any) {
			error = err?.message || 'Failed to create share link';
		} finally {
			isCreating = false;
		}
	}

	async function handleRevoke(shareId: string) {
		revokingId = shareId;
		error = null;
		try {
			const res = await sharesApi.revokeShare(shareId);
			links = links.map((l) => (l.share_id === shareId ? res.share : l));
			toast.info('Share Link Revoked', 'Recipients immediately receive 410 Gone');
		} catch (err: any) {
			error = err?.message || 'Failed to revoke share link';
		} finally {
			revokingId = null;
		}
	}

	async function copyShareUrl(share: ShareLinkView) {
		const fullUrl =
			typeof window !== 'undefined'
				? `${window.location.origin}${share.share_url}`
				: share.share_url;
		if (typeof navigator !== 'undefined' && navigator.clipboard) {
			await navigator.clipboard.writeText(fullUrl);
			copiedToken = share.token;
			setTimeout(() => {
				if (copiedToken === share.token) copiedToken = null;
			}, 2000);
		}
	}

	function statusBadgeVariant(status: ShareLinkView['status']): 'success' | 'warning' | 'danger' | 'neutral' {
		switch (status) {
			case 'active':
				return 'success';
			case 'expired':
				return 'warning';
			case 'exhausted':
				return 'warning';
			case 'revoked':
				return 'danger';
		}
	}
</script>

{#if isOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200"
		role="dialog"
		aria-modal="true"
		aria-label="Share Links Manager"
		use:focusTrap={{ onClose }}
	>
		<div class="relative w-full max-w-2xl max-h-[88dvh] rounded-2xl border border-edge bg-surface shadow-2xl overflow-hidden flex flex-col">
			<!-- Header -->
			<div class="flex items-center justify-between p-5 border-b border-edge bg-surface-inset shrink-0">
				<div class="flex items-center gap-3 min-w-0">
					<div class="w-10 h-10 rounded-xl bg-accent/10 border border-accent/25 flex items-center justify-center text-accent shrink-0">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8.684 13.342C8.886 12.938 9 12.482 9 12c0-.482-.114-.938-.316-1.342m0 2.684a3 3 0 110-2.684m0 2.684l6.632 3.316m-6.632-6l6.632-3.316m0 0a3 3 0 105.367-2.684 3 3 0 00-5.367 2.684zm0 9.316a3 3 0 105.368 2.684 3 3 0 00-5.368-2.684z" />
						</svg>
					</div>
					<div class="flex flex-col min-w-0">
						<h3 class="text-base font-bold text-ink tracking-tight truncate">
							{item ? `Share "${item.name}"` : 'Manage Active Share Links'}
						</h3>
						<span class="text-xs text-ink-muted truncate font-mono">
							{item ? `${item.file_type.toUpperCase()} • ${item.path}` : 'Expiring, password-protected & capped recipient links'}
						</span>
					</div>
				</div>
				<button
					type="button"
					onclick={onClose}
					aria-label="Close dialog"
					class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<!-- Scrollable Body -->
			<div class="p-5 flex flex-col gap-5 overflow-y-auto">
				{#if error}
					<div class="p-3 rounded-xl border border-red-500/35 bg-red-500/10 text-xs text-red-700 dark:text-red-300">
						{error}
					</div>
				{/if}

				{#if item && rootId}
					<form onsubmit={handleCreate} class="p-4 rounded-xl bg-surface-inset border border-edge flex flex-col gap-4">
						<div class="flex items-center justify-between">
							<span class="text-xs font-bold uppercase tracking-wider text-ink">Create New Public / Private Share Link</span>
							<Badge variant="info" size="sm">Containment Isolated</Badge>
						</div>

						<div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
							<Input
								label="Password Protection (Optional Argon2id)"
								type="password"
								placeholder="Leave blank for open link"
								bind:value={password}
							/>

							<div class="flex flex-col gap-1.5">
								<label for="share-expiry-select" class="text-xs font-medium text-ink-secondary">Expiration Window</label>
								<select
									id="share-expiry-select"
									bind:value={expiryPreset}
									class="w-full px-3 py-2 rounded-xl bg-surface-elevated border border-edge text-xs text-ink focus:outline-none focus:border-accent"
								>
									<option value="1">1 Hour</option>
									<option value="24">24 Hours</option>
									<option value="168">7 Days</option>
									<option value="720">30 Days</option>
									<option value="never">No Expiration</option>
								</select>
							</div>

							<Input
								label="Max Downloads Limit (Optional)"
								type="number"
								placeholder="Unlimited if blank"
								bind:value={maxDownloadsStr}
							/>

							<Input
								label="Note / Recipient Label (Optional)"
								type="text"
								placeholder="e.g. Client Review"
								bind:value={label}
							/>
						</div>

						<div class="flex justify-end">
							<Button variant="primary" type="submit" loading={isCreating}>
								Generate Share Link
							</Button>
						</div>
					</form>
				{/if}

				<!-- Existing Links -->
				<div class="flex flex-col gap-2.5">
					<div class="flex items-center justify-between text-xs">
						<span class="font-semibold uppercase tracking-wider text-ink-muted">
							{item ? 'Links for This Item' : 'All Created Share Links'} ({links.length})
						</span>
					</div>

					{#if isLoading}
						<div class="py-8 flex items-center justify-center gap-2 text-xs text-ink-muted">
							<div class="w-5 h-5 rounded-full border-2 border-accent border-t-transparent animate-spin"></div>
							<span>Loading share links...</span>
						</div>
					{:else if links.length === 0}
						<div class="py-8 text-center text-xs text-ink-muted rounded-xl border border-dashed border-edge">
							No share links created yet.
						</div>
					{:else}
						<div class="flex flex-col gap-2.5">
							{#each links as share (share.share_id)}
								<div class="p-3.5 rounded-xl bg-surface-elevated border border-edge flex flex-col gap-2.5 text-xs">
									<div class="flex flex-wrap items-center justify-between gap-2">
										<div class="flex flex-wrap items-center gap-2 min-w-0">
											<span class="font-bold text-ink truncate">{share.target_name}</span>
											<Badge variant={statusBadgeVariant(share.status)} size="sm">
												{share.status.toUpperCase()}
											</Badge>
											{#if share.has_password}
												<Badge variant="info" size="sm">Password Protected</Badge>
											{/if}
											{#if share.label}
												<Badge variant="neutral" size="sm">{share.label}</Badge>
											{/if}
										</div>

										<div class="flex items-center gap-1.5">
											{#if share.status === 'active'}
												<Button variant="secondary" size="sm" onclick={() => void copyShareUrl(share)}>
													{copiedToken === share.token ? 'Copied URL!' : 'Copy URL'}
												</Button>
												<Button
													variant="danger"
													size="sm"
													loading={revokingId === share.share_id}
													onclick={() => void handleRevoke(share.share_id)}
												>
													Revoke
												</Button>
											{/if}
										</div>
									</div>

									<div class="flex flex-wrap items-center justify-between gap-2 text-[11px] text-ink-muted font-mono">
										<a
											href={share.share_url}
											target="_blank"
											rel="noopener noreferrer"
											class="text-accent hover:underline truncate max-w-xs"
										>
											{share.share_url}
										</a>
										<span>
											Downloads: {share.download_count}{share.max_downloads ? ` / ${share.max_downloads}` : ''}
											{#if share.expires_at_epoch_secs}
												• Expires: {new Date(share.expires_at_epoch_secs * 1000).toLocaleString()}
											{/if}
										</span>
									</div>
								</div>
							{/each}
						</div>
					{/if}
				</div>
			</div>

			<div class="flex justify-end px-5 py-3.5 border-t border-edge bg-surface-inset shrink-0">
				<Button variant="ghost" size="sm" onclick={onClose}>Close</Button>
			</div>
		</div>
	</div>
{/if}
