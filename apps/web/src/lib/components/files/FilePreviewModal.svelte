<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import { formatBytes } from '$lib/stores/storage.svelte';
	import { api } from '$lib/api/client';
	import { filesApi } from '$lib/api/files';
	import { classifyPreviewKind, parseMarkdownBlocks, type FilePreviewKind } from '$lib/utils/filePreview';
	import type { FileItemView } from '$lib/types/files';

	interface Props {
		rootId: string | null;
		item: FileItemView | null;
		isOpen: boolean;
		onClose: () => void;
		onInspectMetadata?: (item: FileItemView) => void;
	}

	let { rootId, item, isOpen, onClose, onInspectMetadata }: Props = $props();

	const MAX_TEXT_PREVIEW_BYTES = 1_500_000;

	let previewKind = $derived<FilePreviewKind>(
		item ? classifyPreviewKind(item.name, item.mime_type) : 'unsupported'
	);

	let isLoading = $state(false);
	let error = $state<string | null>(null);
	let textContent = $state<string | null>(null);
	let objectUrl = $state<string | null>(null);
	let showRawMarkdown = $state(false);
	let copiedText = $state(false);
	let truncated = $state(false);

	let markdownBlocks = $derived(
		previewKind === 'markdown' && textContent ? parseMarkdownBlocks(textContent) : []
	);

	let codeLines = $derived.by(() => {
		if (!textContent) return [];
		return textContent.replace(/\r\n/g, '\n').split('\n');
	});

	$effect(() => {
		const active = isOpen;
		const rid = rootId;
		const currentItem = item;
		if (!active || !rid || !currentItem || currentItem.file_type === 'directory') {
			objectUrl = null;
			textContent = null;
			error = null;
			isLoading = false;
			return;
		}

		const currentKind = classifyPreviewKind(currentItem.name, currentItem.mime_type);
		if (currentKind === 'unsupported') {
			objectUrl = null;
			textContent = null;
			error = null;
			isLoading = false;
			return;
		}

		let cancelled = false;
		let localUrl: string | null = null;
		const controller = new AbortController();
		objectUrl = null;
		textContent = null;
		error = null;
		const isTruncated =
			(currentKind === 'code' || currentKind === 'markdown') &&
			currentItem.size_bytes > MAX_TEXT_PREVIEW_BYTES;
		truncated = isTruncated;
		showRawMarkdown = false;
		copiedText = false;
		isLoading = true;

		const url = `${api.getBaseUrl()}${filesApi.getDownloadUrl(rid, currentItem.path, true)}`;
		const token = api.getAccessToken();
		const headers: Record<string, string> = {};
		if (token) headers['Authorization'] = `Bearer ${token}`;

		if (isTruncated) {
			headers['Range'] = `bytes=0-${MAX_TEXT_PREVIEW_BYTES - 1}`;
		}

		fetch(url, { headers, signal: controller.signal })
			.then(async (res) => {
				if (!res.ok) {
					throw new Error(`HTTP ${res.status} while loading preview`);
				}
				if (currentKind === 'code' || currentKind === 'markdown') {
					let txt = await res.text();
					if (currentItem.name.toLowerCase().endsWith('.json') && !isTruncated) {
						try {
							txt = JSON.stringify(JSON.parse(txt), null, 2);
						} catch {
							// Keep raw text when partial or malformed JSON
						}
					}
					if (!cancelled) textContent = txt;
				} else {
					const blob = await res.blob();
					if (!cancelled && typeof URL.createObjectURL === 'function') {
						localUrl = URL.createObjectURL(blob);
						objectUrl = localUrl;
					}
				}
			})
			.catch((err: any) => {
				if (!cancelled && err?.name !== 'AbortError') {
					error = err?.message || 'Unable to load preview';
				}
			})
			.finally(() => {
				if (!cancelled) isLoading = false;
			});

		return () => {
			cancelled = true;
			controller.abort();
			if (localUrl && typeof URL.revokeObjectURL === 'function') {
				URL.revokeObjectURL(localUrl);
				localUrl = null;
			}
			objectUrl = null;
		};
	});

	async function copyTextPreview() {
		if (textContent && typeof navigator !== 'undefined' && navigator.clipboard) {
			await navigator.clipboard.writeText(textContent);
			copiedText = true;
			setTimeout(() => (copiedText = false), 2000);
		}
	}

	async function handleAuthenticatedDownload() {
		if (!rootId || !item) return;
		const url = `${api.getBaseUrl()}${filesApi.getDownloadUrl(rootId, item.path, false)}`;
		const token = api.getAccessToken();
		const res = await fetch(url, {
			headers: token ? { Authorization: `Bearer ${token}` } : {}
		});
		if (!res.ok) return;
		const blob = await res.blob();
		if (typeof URL.createObjectURL === 'function') {
			const dlUrl = URL.createObjectURL(blob);
			const a = document.createElement('a');
			a.href = dlUrl;
			a.download = item.name;
			document.body.appendChild(a);
			a.click();
			a.remove();
			URL.revokeObjectURL(dlUrl);
		}
	}
</script>

{#if isOpen && item}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-6 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200"
		role="dialog"
		aria-modal="true"
		aria-label="Inline File Preview"
		use:focusTrap={{ onClose }}
	>
		<div class="relative w-full max-w-5xl max-h-[90dvh] rounded-2xl border border-edge bg-surface shadow-2xl overflow-hidden flex flex-col">
			<!-- Header -->
			<div class="flex items-center justify-between gap-3 px-5 py-4 border-b border-edge bg-surface-inset shrink-0">
				<div class="flex items-center gap-3 min-w-0">
					<div class="w-9 h-9 rounded-xl bg-accent/10 border border-accent/25 flex items-center justify-center text-accent shrink-0">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 12a3 3 0 11-6 0 3 3 0 016 0z" />
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M2.458 12C3.732 7.943 7.523 5 12 5c4.478 0 8.268 2.943 9.542 7-1.274 4.057-5.064 7-9.542 7-4.477 0-8.268-2.943-9.542-7z" />
						</svg>
					</div>
					<div class="flex flex-col min-w-0">
						<div class="flex items-center gap-2">
							<h3 class="text-sm sm:text-base font-bold text-ink truncate">{item.name}</h3>
							<Badge variant="info" size="sm">{previewKind.toUpperCase()}</Badge>
						</div>
						<span class="text-xs text-ink-muted font-mono truncate">
							{item.path} • {formatBytes(item.size_bytes)}
						</span>
					</div>
				</div>

				<div class="flex items-center gap-2 shrink-0">
					{#if previewKind === 'markdown' && textContent}
						<Button variant="ghost" size="sm" onclick={() => (showRawMarkdown = !showRawMarkdown)}>
							{showRawMarkdown ? 'Rendered' : 'Raw Markdown'}
						</Button>
					{/if}
					{#if (previewKind === 'code' || previewKind === 'markdown') && textContent}
						<Button variant="secondary" size="sm" onclick={copyTextPreview}>
							{copiedText ? 'Copied!' : 'Copy Text'}
						</Button>
					{/if}
					{#if onInspectMetadata}
						<Button
							variant="ghost"
							size="sm"
							onclick={() => {
								onClose();
								onInspectMetadata(item);
							}}
						>
							BLAKE3 Info
						</Button>
					{/if}
					<Button variant="outline" size="sm" onclick={handleAuthenticatedDownload}>
						Download
					</Button>
					<button
						type="button"
						onclick={onClose}
						aria-label="Close preview"
						class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors"
					>
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
						</svg>
					</button>
				</div>
			</div>

			<!-- Preview Viewport -->
			<div class="flex-1 overflow-auto bg-canvas/50 p-4 sm:p-5">
				{#if isLoading}
					<div class="py-20 flex flex-col items-center justify-center gap-3 text-ink-muted">
						<div class="w-8 h-8 rounded-full border-2 border-accent border-t-transparent animate-spin"></div>
						<span class="text-xs">Loading authenticated preview stream...</span>
					</div>
				{:else if error}
					<div class="p-4 rounded-xl border border-red-500/35 bg-red-500/10 text-xs text-red-700 dark:text-red-300">
						{error}
					</div>
				{:else if previewKind === 'pdf' && objectUrl}
					<iframe
						src={objectUrl}
						title={`PDF Preview: ${item.name}`}
						class="w-full h-[70dvh] rounded-xl border border-edge bg-white"
					></iframe>
				{:else if previewKind === 'image' && objectUrl}
					<div class="flex items-center justify-center min-h-[300px]">
						<img
							src={objectUrl}
							alt={item.name}
							class="max-w-full max-h-[70dvh] rounded-xl border border-edge shadow-lg object-contain"
						/>
					</div>
				{:else if previewKind === 'audio' && objectUrl}
					<div class="py-12 flex flex-col items-center justify-center gap-4">
						<div class="w-16 h-16 rounded-2xl bg-accent/15 border border-accent/30 flex items-center justify-center text-accent">
							<svg class="w-8 h-8" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 19V6l12-3v13M9 19c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zm12-3c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2z" />
							</svg>
						</div>
						<span class="text-sm font-semibold text-ink">{item.name}</span>
						<audio src={objectUrl} controls class="w-full max-w-md"></audio>
					</div>
				{:else if previewKind === 'video' && objectUrl}
					<div class="flex items-center justify-center">
						<video src={objectUrl} controls class="w-full max-h-[70dvh] rounded-xl border border-edge bg-black">
							<track kind="captions" />
						</video>
					</div>
				{:else if previewKind === 'markdown' && textContent !== null}
					{#if showRawMarkdown}
						<pre class="p-4 rounded-xl border border-edge bg-surface-inset text-xs font-mono text-ink overflow-x-auto leading-relaxed whitespace-pre-wrap">{textContent}</pre>
					{:else}
						<article class="max-w-3xl mx-auto p-6 rounded-xl border border-edge bg-surface flex flex-col gap-3 text-ink">
							{#each markdownBlocks as block}
								{#if block.type === 'h1'}
									<h1 class="text-2xl font-bold tracking-tight border-b border-edge pb-2">{block.text}</h1>
								{:else if block.type === 'h2'}
									<h2 class="text-lg font-bold tracking-tight pt-2">{block.text}</h2>
								{:else if block.type === 'h3'}
									<h3 class="text-base font-semibold pt-1">{block.text}</h3>
								{:else if block.type === 'quote'}
									<blockquote class="pl-4 border-l-2 border-accent text-sm italic text-ink-secondary">{block.text}</blockquote>
								{:else if block.type === 'code'}
									<pre class="p-3.5 rounded-lg bg-surface-inset border border-edge text-xs font-mono overflow-x-auto text-ink">{block.content}</pre>
								{:else if block.type === 'list'}
									<ul class="list-disc pl-6 space-y-1 text-sm text-ink-secondary">
										{#each block.items as li}
											<li>{li}</li>
										{/each}
									</ul>
								{:else}
									<p class="text-sm leading-relaxed text-ink-secondary">{block.text}</p>
								{/if}
							{/each}
						</article>
					{/if}
				{:else if previewKind === 'code' && textContent !== null}
					<div class="rounded-xl border border-edge bg-surface overflow-hidden">
						{#if truncated}
							<div class="px-4 py-2 bg-amber-500/10 border-b border-amber-500/30 text-xs text-amber-800 dark:text-amber-200">
								Preview truncated to first 1.5 MB ({formatBytes(item.size_bytes)} total). Use Download for the full file.
							</div>
						{/if}
						<div class="overflow-x-auto text-xs font-mono leading-relaxed">
							<table class="w-full border-collapse">
								<tbody>
									{#each codeLines as line, idx}
										<tr class="hover:bg-surface-elevated/60">
											<td class="px-3 py-0.5 text-right text-ink-muted select-none border-r border-edge w-12 align-top">{idx + 1}</td>
											<td class="px-4 py-0.5 text-ink whitespace-pre">{line}</td>
										</tr>
									{/each}
								</tbody>
							</table>
						</div>
					</div>
				{:else}
					<div class="py-16 flex flex-col items-center justify-center gap-3 text-center">
						<Badge variant="neutral">Binary / Non-Inline Format</Badge>
						<p class="text-sm text-ink-secondary max-w-md">
							Inline rendering is not available for <span class="font-mono text-ink">{item.name}</span> ({item.mime_type || 'application/octet-stream'}). Download the file to open it locally.
						</p>
						<Button variant="primary" size="sm" onclick={handleAuthenticatedDownload}>
							Download ({formatBytes(item.size_bytes)})
						</Button>
					</div>
				{/if}
			</div>
		</div>
	</div>
{/if}
