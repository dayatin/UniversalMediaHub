<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import Card from '$lib/components/Card.svelte';
	import { formatBytes } from '$lib/stores/storage.svelte';
	import { sharesApi } from '$lib/api/shares';
	import { classifyPreviewKind } from '$lib/utils/filePreview';
	import type { PublicShareInfoResponse, PublicSharedChildEntry } from '$lib/types/shares';

	interface Props {
		token: string;
	}

	let { token }: Props = $props();

	let info = $state<PublicShareInfoResponse | null>(null);
	let unlockTicket = $state<string | null>(null);
	let currentSubPath = $state<string>('/');
	let isLoading = $state(true);
	let errorCode = $state<string | null>(null);
	let errorStatus = $state<number | null>(null);
	let errorMessage = $state<string | null>(null);

	let password = $state('');
	let isUnlocking = $state(false);
	let unlockError = $state<string | null>(null);

	let inlinePreviewUrl = $state<string | null>(null);
	let inlinePreviewText = $state<string | null>(null);

	async function loadShareInfo(subPath = '/', ticket: string | null = unlockTicket) {
		isLoading = true;
		errorMessage = null;
		errorCode = null;
		errorStatus = null;
		try {
			const res = await sharesApi.getPublicShareInfo(token, {
				unlockTicket: ticket,
				path: subPath === '/' ? undefined : subPath
			});
			info = res;
			currentSubPath = subPath;
			inlinePreviewUrl = null;
			inlinePreviewText = null;
		} catch (err: any) {
			info = null;
			errorStatus = err?.status ?? null;
			errorCode = err?.code ?? null;
			errorMessage = err?.message || 'Unable to load shared item';
		} finally {
			isLoading = false;
		}
	}

	$effect(() => {
		const _tok = token;
		unlockTicket = null;
		currentSubPath = '/';
		void loadShareInfo('/', null);
	});

	async function handleUnlock(e: Event) {
		e.preventDefault();
		if (!password) {
			unlockError = 'Please enter the share password';
			return;
		}
		isUnlocking = true;
		unlockError = null;
		try {
			const res = await sharesApi.unlockPublicShare(token, password);
			unlockTicket = res.unlock_ticket;
			password = '';
			await loadShareInfo(currentSubPath, res.unlock_ticket);
		} catch (err: any) {
			if (err?.status === 429 && err?.retryAfter) {
				unlockError = `Too many failed attempts. Please wait ${err.retryAfter}s before retrying.`;
			} else {
				unlockError = err?.message || 'Incorrect share password';
			}
		} finally {
			isUnlocking = false;
		}
	}

	async function loadInlinePreview() {
		if (!info || info.entry_kind !== 'file') return;
		const kind = classifyPreviewKind(info.target_name, info.mime_type);
		const url = sharesApi.getPublicDownloadUrl(token, {
			unlockTicket,
			inline: true
		});
		if (kind === 'code' || kind === 'markdown') {
			const res = await fetch(url);
			if (res.ok) {
				inlinePreviewText = await res.text();
				inlinePreviewUrl = null;
			}
		} else if (kind === 'pdf' || kind === 'image' || kind === 'audio' || kind === 'video') {
			inlinePreviewUrl = url;
			inlinePreviewText = null;
		}
	}

	function handleEntryClick(entry: PublicSharedChildEntry) {
		if (entry.file_type === 'directory') {
			void loadShareInfo(entry.relative_path, unlockTicket);
		}
	}
</script>

<div class="min-h-screen bg-canvas text-ink flex flex-col items-center justify-center p-4 sm:p-8">
	<div class="w-full max-w-3xl flex flex-col gap-5">
		<!-- Brand Header -->
		<div class="flex items-center justify-between">
			<div class="flex items-center gap-3">
				<div class="w-10 h-10 rounded-xl bg-accent flex items-center justify-center text-accent-ink text-xs font-bold tracking-tight shadow">
					UMH
				</div>
				<div class="flex flex-col">
					<span class="text-sm font-bold text-ink">Universal Media Hub</span>
					<span class="text-[11px] text-ink-muted">Secure Sandbox-Isolated Share Link</span>
				</div>
			</div>
			<a href="/" class="text-xs text-accent hover:underline">Open Hub →</a>
		</div>

		{#if isLoading}
			<Card class="p-12 flex flex-col items-center justify-center gap-3">
				<div class="w-8 h-8 rounded-full border-2 border-accent border-t-transparent animate-spin"></div>
				<span class="text-xs text-ink-muted">Verifying share token...</span>
			</Card>
		{:else if errorMessage}
			<Card class="p-8 sm:p-10 flex flex-col items-center text-center gap-4 border-edge bg-surface">
				<Badge variant={errorStatus === 410 ? 'danger' : 'warning'}>
					{errorStatus === 410 ? '410 GONE — LINK UNAVAILABLE' : `HTTP ${errorStatus ?? 404}`}
				</Badge>
				<h1 class="text-xl font-bold text-ink">
					{#if errorCode === 'SHARE_REVOKED'}
						Share Link Revoked
					{:else if errorCode === 'SHARE_EXPIRED'}
						Share Link Expired
					{:else if errorCode === 'SHARE_DOWNLOAD_LIMIT_REACHED'}
						Download Limit Reached
					{:else if errorCode === 'PUBLIC_SHARES_DISABLED'}
						Public Sharing Disabled
					{:else}
						Shared Resource Unavailable
					{/if}
				</h1>
				<p class="text-xs text-ink-muted max-w-md">{errorMessage}</p>
			</Card>
		{:else if info}
			<Card class="p-6 flex flex-col gap-5 border-edge bg-surface shadow-xl">
				<div class="flex flex-col sm:flex-row sm:items-center justify-between gap-3 border-b border-edge pb-4">
					<div class="flex flex-col gap-1 min-w-0">
						<div class="flex flex-wrap items-center gap-2">
							<h1 class="text-lg sm:text-xl font-bold text-ink truncate">{info.target_name}</h1>
							<Badge variant="info" size="sm">
								{info.entry_kind === 'folder' ? 'Shared Folder' : 'Shared File'}
							</Badge>
							{#if info.requires_password}
								<Badge variant={info.unlocked ? 'success' : 'warning'} size="sm">
									{info.unlocked ? 'Unlocked' : 'Password Locked'}
								</Badge>
							{/if}
						</div>
						<div class="flex flex-wrap items-center gap-3 text-xs text-ink-muted">
							{#if info.label}
								<span>{info.label}</span>
							{/if}
							{#if info.size_bytes != null}
								<span>{formatBytes(info.size_bytes)}</span>
							{/if}
							{#if info.remaining_downloads != null}
								<span>{info.remaining_downloads} download(s) remaining</span>
							{/if}
							{#if info.expires_at_epoch_secs}
								<span>Expires {new Date(info.expires_at_epoch_secs * 1000).toLocaleString()}</span>
							{/if}
						</div>
					</div>
				</div>

				{#if !info.unlocked}
					<form onsubmit={handleUnlock} class="flex flex-col gap-4 py-4 max-w-sm mx-auto w-full">
						<div class="flex flex-col gap-1 text-center">
							<h2 class="text-base font-bold text-ink">Password Required</h2>
							<p class="text-xs text-ink-muted">
								Enter the password provided by the owner to access "{info.target_name}".
							</p>
						</div>

						{#if unlockError}
							<div class="p-3 rounded-xl border border-red-500/35 bg-red-500/10 text-xs text-red-700 dark:text-red-300">
								{unlockError}
							</div>
						{/if}

						<input
							type="password"
							aria-label="Share Password"
							placeholder="Enter share password..."
							bind:value={password}
							required
							class="w-full px-3.5 py-2.5 rounded-xl bg-surface-elevated border border-edge text-sm text-ink focus:outline-none focus:border-accent"
						/>

						<Button variant="primary" type="submit" loading={isUnlocking}>
							Unlock Share
						</Button>
					</form>
				{:else if info.entry_kind === 'file'}
					<div class="flex flex-wrap items-center justify-between gap-3">
						<div class="flex flex-wrap items-center gap-2">
							<a
								href={sharesApi.getPublicDownloadUrl(token, { unlockTicket })}
								download={info.target_name}
								class="inline-flex items-center justify-center gap-2 px-4 py-2 rounded-xl bg-accent text-accent-ink text-xs font-semibold hover:opacity-90 transition-opacity"
							>
								Download File
							</a>
							{#if classifyPreviewKind(info.target_name, info.mime_type) !== 'unsupported'}
								<Button variant="outline" size="sm" onclick={() => void loadInlinePreview()}>
									Preview Inline
								</Button>
							{/if}
						</div>
					</div>

					{#if inlinePreviewText !== null}
						<pre class="p-4 rounded-xl bg-surface-inset border border-edge text-xs font-mono text-ink overflow-auto max-h-96 whitespace-pre-wrap">{inlinePreviewText}</pre>
					{:else if inlinePreviewUrl}
						{@const kind = classifyPreviewKind(info.target_name, info.mime_type)}
						{#if kind === 'pdf'}
							<iframe src={inlinePreviewUrl} title={info.target_name} class="w-full h-[65vh] rounded-xl border border-edge bg-white"></iframe>
						{:else if kind === 'image'}
							<img src={inlinePreviewUrl} alt={info.target_name} class="max-h-[65vh] rounded-xl border border-edge mx-auto object-contain" />
						{:else if kind === 'audio'}
							<audio src={inlinePreviewUrl} controls class="w-full"></audio>
						{:else if kind === 'video'}
							<video src={inlinePreviewUrl} controls class="w-full max-h-[65vh] rounded-xl bg-black">
								<track kind="captions" />
							</video>
						{/if}
					{/if}
				{:else}
					<div class="flex flex-wrap items-center justify-between gap-3">
						<div class="flex items-center gap-2 text-xs text-ink-muted font-mono">
							{#if currentSubPath !== '/'}
								<Button variant="ghost" size="sm" onclick={() => void loadShareInfo('/', unlockTicket)}>
									← Folder Root
								</Button>
							{/if}
							<span>Path: {currentSubPath}</span>
						</div>

						<a
							href={sharesApi.getPublicDownloadUrl(token, {
								unlockTicket,
								path: currentSubPath === '/' ? undefined : currentSubPath
							})}
							download={`${info.target_name}.zip`}
							class="inline-flex items-center justify-center gap-2 px-4 py-2 rounded-xl bg-accent text-accent-ink text-xs font-semibold hover:opacity-90 transition-opacity"
						>
							Download Folder (.zip)
						</a>
					</div>

					<div class="rounded-xl border border-edge overflow-hidden">
						{#if info.entries.length === 0}
							<div class="p-8 text-center text-xs text-ink-muted">This shared folder is empty.</div>
						{:else}
							<div class="divide-y divide-edge">
								{#each info.entries as child (child.relative_path)}
									<div class="px-4 py-2.5 flex items-center justify-between gap-3 text-xs hover:bg-surface-elevated">
										<button
											type="button"
											onclick={() => handleEntryClick(child)}
											class="font-medium text-ink hover:text-accent text-left truncate {child.file_type === 'directory' ? 'cursor-pointer' : 'cursor-default'}"
										>
											{child.file_type === 'directory' ? '📁' : '📄'} {child.name}
										</button>
										<div class="flex items-center gap-3 shrink-0">
											<span class="font-mono text-ink-muted">
												{child.file_type === 'directory' ? 'Folder' : formatBytes(child.size_bytes)}
											</span>
											{#if child.file_type === 'file'}
												<a
													href={sharesApi.getPublicDownloadUrl(token, {
														unlockTicket,
														path: child.relative_path
													})}
													download={child.name}
													class="text-accent hover:underline font-semibold"
												>
													Download
												</a>
											{/if}
										</div>
									</div>
								{/each}
							</div>
						{/if}
					</div>
				{/if}
			</Card>
		{/if}
	</div>
</div>
