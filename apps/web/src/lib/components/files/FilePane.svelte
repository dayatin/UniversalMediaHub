<script lang="ts">
	import { files, type ExplorerPaneState, type PaneId } from '$lib/stores/files.svelte';
	import { storage, formatBytes } from '$lib/stores/storage.svelte';
	import { auth } from '$lib/stores/auth.svelte';
	import { filesApi } from '$lib/api/files';
	import Button from '$lib/components/Button.svelte';
	import Card from '$lib/components/Card.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import type { FileItemView } from '$lib/types/files';

	interface Props {
		pane: ExplorerPaneState;
		otherPane?: ExplorerPaneState | null;
		dualPaneEnabled?: boolean;
		onPreview: (pane: ExplorerPaneState, item: FileItemView) => void;
		onMetadata: (pane: ExplorerPaneState, item: FileItemView) => void;
		onVersions: (pane: ExplorerPaneState, item: FileItemView) => void;
		onShare?: (pane: ExplorerPaneState, item: FileItemView) => void;
		onRename: (pane: ExplorerPaneState, item: FileItemView) => void;
		onCreateFolder: (pane: ExplorerPaneState) => void;
	}

	let {
		pane,
		otherPane = null,
		dualPaneEnabled = false,
		onPreview,
		onMetadata,
		onVersions,
		onShare,
		onRename,
		onCreateFolder
	}: Props = $props();

	let fileInputRef = $state<HTMLInputElement | null>(null);
	let isPaneDropHover = $state(false);
	let folderDropHoverPath = $state<string | null>(null);

	let currentRoot = $derived(storage.roots.find((r) => r.root_id === pane.currentRootId) ?? null);
	let isReadOnlyRoot = $derived(
		currentRoot?.access_mode === 'ReadOnly' || currentRoot?.status === 'ReadOnlyLocked'
	);
	let isActivePane = $derived(files.activePaneId === pane.paneId);

	function handleRootChange(e: Event) {
		files.setActivePane(pane.paneId);
		const target = e.target as HTMLSelectElement;
		if (target.value) {
			void pane.navigateTo(target.value, '/').catch(() => {});
		}
	}

	function handleItemClick(item: FileItemView) {
		files.setActivePane(pane.paneId);
		if (item.file_type === 'directory') {
			if (pane.currentRootId) {
				void pane.navigateTo(pane.currentRootId, item.path).catch(() => {});
			}
		} else {
			onPreview(pane, item);
		}
	}

	async function handleDelete(item: FileItemView) {
		files.setActivePane(pane.paneId);
		const label = item.file_type === 'directory' ? 'folder' : 'file';
		if (confirm(`Are you sure you want to delete ${label} "${item.name}"?`)) {
			await pane.deleteEntry(item.path, true);
		}
	}

	function triggerUpload() {
		files.setActivePane(pane.paneId);
		fileInputRef?.click();
	}

	function handleFileInput(e: Event) {
		const target = e.target as HTMLInputElement;
		if (target.files && target.files.length > 0) {
			void files.uploadFiles(target.files, 2, pane);
			target.value = '';
		}
	}

	async function handleBatchDelete() {
		const count = pane.selectedPaths.length;
		if (count === 0) return;
		if (confirm(`Delete ${count} selected item${count > 1 ? 's' : ''}?`)) {
			await pane.deleteSelected();
		}
	}

	async function handleBatchTransferToOtherPane() {
		if (!otherPane || !pane.currentRootId || !otherPane.currentRootId) return;
		const items = pane.selectedEntries;
		if (items.length === 0) return;
		for (const item of items) {
			try {
				await files.transferItem(
					pane.currentRootId,
					item,
					otherPane.currentRootId,
					otherPane.currentPath,
					files.transferMode
				);
			} catch {
				break;
			}
		}
	}

	function onDragStartItem(e: DragEvent, item: FileItemView) {
		if (!pane.currentRootId || !auth.isAuthenticated) {
			e.preventDefault();
			return;
		}
		files.activeDrag = {
			sourcePaneId: pane.paneId,
			sourceRootId: pane.currentRootId,
			item
		};
		if (e.dataTransfer) {
			e.dataTransfer.effectAllowed = 'copyMove';
			e.dataTransfer.setData(
				'application/x-umh-vfs-item',
				JSON.stringify({
					sourcePaneId: pane.paneId,
					sourceRootId: pane.currentRootId,
					item
				})
			);
		}
	}

	function onDragEndItem() {
		files.activeDrag = null;
		isPaneDropHover = false;
		folderDropHoverPath = null;
	}

	function extractDragPayload(e: DragEvent): { sourcePaneId: PaneId; sourceRootId: string; item: FileItemView } | null {
		if (files.activeDrag) return files.activeDrag;
		const raw = e.dataTransfer?.getData('application/x-umh-vfs-item');
		if (!raw) return null;
		try {
			return JSON.parse(raw);
		} catch {
			return null;
		}
	}

	function onDragOverTarget(e: DragEvent, folderPath?: string) {
		if (!files.activeDrag && !e.dataTransfer?.types.includes('application/x-umh-vfs-item')) {
			return;
		}
		e.preventDefault();
		if (e.dataTransfer) {
			e.dataTransfer.dropEffect = files.transferMode === 'copy' ? 'copy' : 'move';
		}
		if (folderPath) {
			folderDropHoverPath = folderPath;
			isPaneDropHover = false;
		} else {
			isPaneDropHover = true;
			folderDropHoverPath = null;
		}
	}

	async function onDropOnTarget(e: DragEvent, destFolderPath: string) {
		e.preventDefault();
		e.stopPropagation();
		isPaneDropHover = false;
		folderDropHoverPath = null;

		const payload = extractDragPayload(e);
		if (!payload || !pane.currentRootId) return;
		const mode = e.altKey || e.ctrlKey ? 'copy' : files.transferMode;
		await files.transferItem(
			payload.sourceRootId,
			payload.item,
			pane.currentRootId,
			destFolderPath,
			mode
		);
	}

	function getFileIcon(item: FileItemView): string {
		if (item.file_type === 'directory') {
			return 'M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z';
		}
		const name = item.name.toLowerCase();
		if (name.endsWith('.mp4') || name.endsWith('.mkv') || name.endsWith('.mov') || name.endsWith('.webm') || name.endsWith('.avi')) {
			return 'M15 10l4.553-2.276A1 1 0 0121 8.618v6.764a1 1 0 01-1.447.894L15 14M5 18h8a2 2 0 002-2V8a2 2 0 00-2-2H5a2 2 0 00-2 2v8a2 2 0 002 2z';
		}
		if (name.endsWith('.mp3') || name.endsWith('.flac') || name.endsWith('.wav') || name.endsWith('.m4a') || name.endsWith('.ogg')) {
			return 'M9 19V6l12-3v13M9 19c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zm12-3c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zM9 10l12-3';
		}
		if (name.endsWith('.jpg') || name.endsWith('.jpeg') || name.endsWith('.png') || name.endsWith('.webp') || name.endsWith('.gif')) {
			return 'M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z';
		}
		if (name.endsWith('.zip') || name.endsWith('.tar') || name.endsWith('.gz') || name.endsWith('.7z')) {
			return 'M5 8h14M5 8a2 2 0 110-4h14a2 2 0 110 4M5 8v10a2 2 0 002 2h10a2 2 0 002-2V8m-9 4h4';
		}
		return 'M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z';
	}
</script>

<div
	class="flex flex-col gap-3 rounded-2xl border p-3 sm:p-4 transition-colors {isPaneDropHover
		? 'border-accent bg-accent/10 ring-2 ring-accent/40'
		: dualPaneEnabled && isActivePane
			? 'border-accent/50 bg-surface/60'
			: 'border-edge bg-surface/40'}"
	data-pane-id={pane.paneId}
	role="region"
	aria-label={dualPaneEnabled ? `${pane.paneId === 'left' ? 'Left' : 'Right'} Explorer Pane` : 'File Explorer Pane'}
	onpointerdown={() => files.setActivePane(pane.paneId)}
	onfocusin={() => files.setActivePane(pane.paneId)}
	ondragover={(e) => onDragOverTarget(e)}
	ondragleave={() => {
		isPaneDropHover = false;
	}}
	ondrop={(e) => onDropOnTarget(e, pane.currentPath)}
>
	<input
		bind:this={fileInputRef}
		type="file"
		multiple
		class="hidden"
		onchange={handleFileInput}
	/>

	<!-- Pane Top Bar: Root Selector & Pane Indicator -->
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div class="flex items-center gap-2 min-w-0 flex-1">
			{#if dualPaneEnabled}
				<Badge variant={isActivePane ? 'info' : 'neutral'} size="sm">
					{pane.paneId === 'left' ? 'Left' : 'Right'}
				</Badge>
			{/if}
			<label for={`root-select-${pane.paneId}`} class="text-xs text-ink-muted whitespace-nowrap shrink-0">Root:</label>
			<select
				id={`root-select-${pane.paneId}`}
				value={pane.currentRootId || ''}
				onchange={handleRootChange}
				class="px-2.5 py-1.5 rounded-xl bg-surface-elevated border border-edge text-xs text-ink focus:outline-none focus:border-accent flex-1 min-w-0 truncate"
			>
				{#if storage.roots.length === 0}
					<option value="">No roots mounted</option>
				{:else}
					{#each storage.roots as root}
						<option value={root.root_id}>
							{root.is_remote ? `[${root.node_name || 'Remote'}] ` : ''}{root.name} ({root.status === 'Offline' ? 'Offline' : root.access_mode === 'ReadOnly' ? 'Read-Only' : root.status}) — {root.canonical_host_path}
						</option>
					{/each}
				{/if}
			</select>
		</div>

		<div class="flex items-center gap-1.5 shrink-0">
			{#if currentRoot?.is_remote}
				<Badge variant={currentRoot.status === 'Offline' ? 'danger' : 'info'} size="sm">
					{currentRoot.status === 'Offline' ? `Offline · ${currentRoot.node_name || 'Node'}` : `Remote · ${currentRoot.node_name || 'Node'}`}
				</Badge>
			{/if}
			{#if isReadOnlyRoot}
				<Badge variant="warning" size="sm">Read-Only Lock</Badge>
			{/if}
		</div>
	</div>

	<!-- Breadcrumbs & Actions -->
	<Card class="flex flex-col gap-2.5 p-3 bg-surface/80">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<nav class="flex items-center gap-1 text-xs overflow-x-auto py-0.5 max-w-full" aria-label="Breadcrumb">
				<Button
					variant="ghost"
					size="sm"
					onclick={() => pane.navigateUp()}
					disabled={!pane.parentPath}
					title="Go to parent directory"
					ariaLabel="Go to parent directory"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 10l7-7m0 0l7 7m-7-7v18" />
					</svg>
				</Button>

				{#each pane.breadcrumbs as b, idx}
					{#if idx > 0}
						<span class="text-ink-muted">/</span>
					{/if}
					<button
						type="button"
						onclick={() => pane.currentRootId && pane.navigateTo(pane.currentRootId, b.path)}
						class="px-2 py-1 rounded-lg text-xs font-medium transition-colors {idx === pane.breadcrumbs.length - 1
							? 'text-ink bg-surface-elevated font-bold'
							: 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
					>
						{b.name}
					</button>
				{/each}
			</nav>

			<div class="flex flex-wrap items-center gap-1.5">
				{#if auth.isAuthenticated && !isReadOnlyRoot}
					<Button variant="secondary" size="sm" onclick={() => onCreateFolder(pane)}>
						New Folder
					</Button>
					<Button variant="primary" size="sm" onclick={triggerUpload}>
						Upload
					</Button>
				{/if}
				<Button
					variant="ghost"
					size="sm"
					onclick={() => pane.refresh()}
					loading={pane.isLoading}
					title="Refresh folder listing"
					ariaLabel="Refresh folder listing"
				>
					<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
					</svg>
				</Button>
				<div class="flex items-center rounded-lg bg-surface-elevated border border-edge p-0.5">
					<button
						type="button"
						onclick={() => (pane.viewMode = 'table')}
						aria-label="Table View"
						class="p-1 rounded text-xs transition-colors {pane.viewMode === 'table' ? 'bg-accent text-accent-ink' : 'text-ink-muted hover:text-ink'}"
					>
						<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6h16M4 10h16M4 14h16M4 18h16" />
						</svg>
					</button>
					<button
						type="button"
						onclick={() => (pane.viewMode = 'grid')}
						aria-label="Grid View"
						class="p-1 rounded text-xs transition-colors {pane.viewMode === 'grid' ? 'bg-accent text-accent-ink' : 'text-ink-muted hover:text-ink'}"
					>
						<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z" />
						</svg>
					</button>
				</div>
			</div>
		</div>

		<!-- Filter Input -->
		<div class="relative w-full">
			<svg class="w-3.5 h-3.5 text-ink-muted absolute left-3 top-1/2 -translate-y-1/2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
				<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
			</svg>
			<input
				type="text"
				bind:value={pane.searchFilter}
				placeholder="Filter items in folder..."
				class="w-full pl-9 pr-4 py-1.5 rounded-lg bg-surface-elevated border border-edge text-xs text-ink placeholder-ink-muted focus:outline-none focus:border-accent"
			/>
		</div>
	</Card>

	<!-- Batch Selection Bar -->
	{#if pane.selectedPaths.length > 0}
		<div class="flex flex-wrap items-center justify-between gap-2 px-3 py-2 rounded-xl border border-accent/40 bg-accent/10 text-xs">
			<div class="flex items-center gap-2 font-semibold text-ink">
				<span class="px-2 py-0.5 rounded bg-accent text-accent-ink font-bold">{pane.selectedPaths.length}</span>
				<span>selected</span>
			</div>
			<div class="flex flex-wrap items-center gap-1.5">
				<Button variant="secondary" size="sm" loading={pane.isBatchOperating} onclick={() => void pane.downloadSelected()}>
					Download
				</Button>
				{#if dualPaneEnabled && otherPane?.currentRootId && auth.isAuthenticated}
					<Button
						variant="primary"
						size="sm"
						loading={files.isTransferring}
						onclick={() => void handleBatchTransferToOtherPane()}
					>
						{files.transferMode === 'move' ? 'Move' : 'Copy'} {pane.paneId === 'left' ? '→ Right' : '← Left'}
					</Button>
				{/if}
				{#if auth.isAuthenticated && !isReadOnlyRoot}
					<Button variant="danger" size="sm" loading={pane.isBatchOperating} onclick={handleBatchDelete}>
						Delete
					</Button>
				{/if}
				<Button variant="ghost" size="sm" onclick={() => pane.clearSelection()}>
					Clear
				</Button>
			</div>
		</div>
	{/if}

	<!-- Directory Entries -->
	{#if pane.isLoading && pane.entries.length === 0}
		<div class="py-16 flex flex-col items-center justify-center gap-3 text-ink-muted">
			<div class="w-7 h-7 rounded-full border-2 border-status-warning border-t-transparent animate-spin"></div>
			<span class="text-xs">Reading directory tree...</span>
		</div>
	{:else if storage.roots.length === 0}
		<Card class="flex flex-col items-center justify-center gap-3 py-14 text-center">
			<h3 class="text-base font-bold text-ink">No Storage Volumes Mounted</h3>
			<p class="text-xs text-ink-muted max-w-sm">Enroll a storage volume in Storage Studio to browse, transfer, and preview files.</p>
			<Button variant="primary" size="sm" onclick={() => (window.location.hash = '#storage')}>Open Storage Studio</Button>
		</Card>
	{:else if pane.filteredEntries.length === 0}
		<Card class="flex flex-col items-center justify-center gap-3 py-14 text-center">
			<h3 class="text-base font-bold text-ink">This Folder is Empty</h3>
			<p class="text-xs text-ink-muted max-w-xs">
				{pane.searchFilter ? `No items matched "${pane.searchFilter}".` : isPaneDropHover ? 'Drop files here to transfer!' : 'Drag files here from another pane or upload files.'}
			</p>
			{#if auth.isAuthenticated && !pane.searchFilter && !isReadOnlyRoot}
				<div class="flex items-center gap-2">
					<Button variant="primary" size="sm" onclick={triggerUpload}>Upload Files</Button>
					<Button variant="outline" size="sm" onclick={() => onCreateFolder(pane)}>New Folder</Button>
				</div>
			{/if}
		</Card>
	{:else if pane.viewMode === 'table'}
		<Card class="p-0 overflow-hidden border-edge">
			<div class="overflow-x-auto">
				<table class="w-full text-left text-xs text-ink-secondary">
					<thead class="bg-surface-inset border-b border-edge text-[11px] uppercase tracking-wider text-ink-muted">
						<tr>
							<th class="py-2.5 pl-3 pr-1 w-8">
								<input
									type="checkbox"
									checked={pane.isAllSelected}
									onchange={() => pane.toggleSelectAll()}
									aria-label="Select all entries"
									class="rounded border-edge accent-blue-500 cursor-pointer"
								/>
							</th>
							<th class="py-2.5 px-3 font-semibold cursor-pointer select-none hover:text-ink" onclick={() => pane.setSort('name')}>
								Name {pane.sortBy === 'name' ? (pane.sortAscending ? '↑' : '↓') : ''}
							</th>
							<th class="py-2.5 px-3 font-semibold cursor-pointer select-none hover:text-ink whitespace-nowrap" onclick={() => pane.setSort('size')}>
								Size {pane.sortBy === 'size' ? (pane.sortAscending ? '↑' : '↓') : ''}
							</th>
							{#if !dualPaneEnabled}
								<th class="hidden md:table-cell py-2.5 px-3 font-semibold cursor-pointer select-none hover:text-ink" onclick={() => pane.setSort('modified')}>
									Modified {pane.sortBy === 'modified' ? (pane.sortAscending ? '↑' : '↓') : ''}
								</th>
							{/if}
							<th class="py-2.5 px-3 text-right font-semibold">Actions</th>
						</tr>
					</thead>
					<tbody class="divide-y divide-edge">
						{#each pane.filteredEntries as item (item.path)}
							{@const isFolderDrop = folderDropHoverPath === item.path}
							<tr
								draggable={auth.isAuthenticated}
								ondragstart={(e) => onDragStartItem(e, item)}
								ondragend={onDragEndItem}
								ondragover={(e) => item.file_type === 'directory' && onDragOverTarget(e, item.path)}
								ondragleave={() => {
									if (folderDropHoverPath === item.path) folderDropHoverPath = null;
								}}
								ondrop={(e) => item.file_type === 'directory' && void onDropOnTarget(e, item.path)}
								class="hover:bg-surface-elevated transition-colors group {pane.selectedSet.has(item.path) ? 'bg-accent/5' : ''} {isFolderDrop ? 'bg-accent/15 ring-1 ring-inset ring-accent' : ''}"
							>
								<td class="py-2.5 pl-3 pr-1 w-8">
									<input
										type="checkbox"
										checked={pane.selectedSet.has(item.path)}
										onchange={() => pane.toggleSelection(item.path)}
										aria-label="Select {item.name}"
										class="rounded border-edge accent-blue-500 cursor-pointer"
									/>
								</td>
								<td class="py-2.5 px-3 max-w-[180px] sm:max-w-xs">
									<button
										type="button"
										onclick={() => handleItemClick(item)}
										class="flex items-center gap-2 text-left font-medium text-ink hover:text-accent transition-colors w-full truncate"
									>
										<svg class="w-4 h-4 flex-shrink-0 {item.file_type === 'directory' ? 'text-status-warning' : 'text-accent'}" fill="none" stroke="currentColor" viewBox="0 0 24 24">
											<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d={getFileIcon(item)} />
										</svg>
										<span class="truncate">{item.name}</span>
									</button>
								</td>
								<td class="py-2.5 px-3 text-ink-muted font-mono whitespace-nowrap">
									{item.file_type === 'directory' ? '—' : formatBytes(item.size_bytes)}
								</td>
								{#if !dualPaneEnabled}
									<td class="hidden md:table-cell py-2.5 px-3 text-ink-muted whitespace-nowrap">
										{item.modified_epoch_secs > 0 ? new Date(item.modified_epoch_secs * 1000).toLocaleDateString() : '—'}
									</td>
								{/if}
								<td class="py-2.5 px-3 text-right whitespace-nowrap">
									<div class="flex items-center justify-end gap-1">
										{#if item.file_type === 'file'}
											<button
												type="button"
												onclick={() => onPreview(pane, item)}
												class="p-1.5 rounded-lg text-ink-muted hover:text-accent hover:bg-surface-elevated transition-colors"
												title="Preview File Inline"
												aria-label={`Preview ${item.name}`}
											>
												<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
													<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 12a3 3 0 11-6 0 3 3 0 016 0z" />
													<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M2.458 12C3.732 7.943 7.523 5 12 5c4.478 0 8.268 2.943 9.542 7-1.274 4.057-5.064 7-9.542 7-4.477 0-8.268-2.943-9.542-7z" />
												</svg>
											</button>
											<a
												href={pane.currentRootId ? filesApi.getDownloadUrl(pane.currentRootId, item.path) : '#'}
												download={item.name}
												class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors"
												title="Download File"
											>
												<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
													<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-4l-4 4m0 0l-4-4m4 4V4" />
												</svg>
											</a>
											<button
												type="button"
												onclick={() => onVersions(pane, item)}
												class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors"
												title="Historical Revisions (.umh-versions)"
											>
												<svg class="w-4 h-4 text-status-warning" fill="none" stroke="currentColor" viewBox="0 0 24 24">
													<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z" />
												</svg>
											</button>
										{/if}
										{#if dualPaneEnabled && otherPane?.currentRootId && auth.isAuthenticated}
											<button
												type="button"
												onclick={() =>
													pane.currentRootId &&
													otherPane?.currentRootId &&
													void files.transferItem(
														pane.currentRootId,
														item,
														otherPane.currentRootId,
														otherPane.currentPath,
														files.transferMode
													)}
												class="px-1.5 py-1 rounded-md text-[11px] font-semibold bg-accent/10 text-accent hover:bg-accent/20 transition-colors"
												title={`${files.transferMode === 'move' ? 'Move' : 'Copy'} to other pane`}
											>
												{pane.paneId === 'left' ? '→' : '←'}
											</button>
										{/if}
										<button
											type="button"
											onclick={() => onMetadata(pane, item)}
											class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors"
											title="Inspect Metadata & BLAKE3 Hash"
										>
											<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
												<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
											</svg>
										</button>
										{#if auth.isAuthenticated && onShare}
											<button
												type="button"
												onclick={() => onShare(pane, item)}
												class="p-1.5 rounded-lg text-ink-muted hover:text-accent hover:bg-surface-elevated transition-colors"
												title="Create / Manage Share Link"
												aria-label={`Share ${item.name}`}
											>
												<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
													<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8.684 13.342C8.886 12.938 9 12.482 9 12c0-.482-.114-.938-.316-1.342m0 2.684a3 3 0 110-2.684m0 2.684l6.632 3.316m-6.632-6l6.632-3.316m0 0a3 3 0 105.367-2.684 3 3 0 00-5.367 2.684zm0 9.316a3 3 0 105.368 2.684 3 3 0 00-5.368-2.684z" />
												</svg>
											</button>
										{/if}
										{#if auth.isAuthenticated && !isReadOnlyRoot}
											<button
												type="button"
												onclick={() => onRename(pane, item)}
												class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors"
												title="Rename"
											>
												<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
													<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z" />
												</svg>
											</button>
											<button
												type="button"
												onclick={() => void handleDelete(item)}
												class="p-1.5 rounded-lg text-ink-muted hover:text-status-danger hover:bg-surface-elevated transition-colors"
												title="Delete"
											>
												<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
													<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />
												</svg>
											</button>
										{/if}
									</div>
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		</Card>
	{:else}
		<div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 gap-3">
			{#each pane.filteredEntries as item (item.path)}
				<Card
					hover={true}
					class="p-3.5 flex flex-col justify-between gap-2.5 text-center group border-edge bg-surface"
				>
					<div
						role="group"
						draggable={auth.isAuthenticated}
						ondragstart={(e) => onDragStartItem(e, item)}
						ondragend={onDragEndItem}
						ondragover={(e) => item.file_type === 'directory' && onDragOverTarget(e, item.path)}
						ondrop={(e) => item.file_type === 'directory' && void onDropOnTarget(e, item.path)}
					>
						<button
							type="button"
							onclick={() => handleItemClick(item)}
							class="flex flex-col items-center gap-2 w-full text-left"
						>
							<div class="w-11 h-11 rounded-xl {item.file_type === 'directory' ? 'bg-amber-500/10 text-status-warning' : 'bg-accent/10 text-accent'} flex items-center justify-center transition-transform group-hover:scale-105">
								<svg class="w-6 h-6" fill="none" stroke="currentColor" viewBox="0 0 24 24">
									<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d={getFileIcon(item)} />
								</svg>
							</div>
							<span class="text-xs font-semibold text-ink truncate w-full group-hover:text-accent transition-colors" title={item.name}>
								{item.name}
							</span>
							<span class="text-[11px] text-ink-muted">
								{item.file_type === 'directory' ? 'Folder' : formatBytes(item.size_bytes)}
							</span>
						</button>
					</div>

					<div class="flex items-center justify-center gap-1 pt-2 border-t border-edge">
						{#if item.file_type === 'file'}
							<button
								type="button"
								onclick={() => onPreview(pane, item)}
								class="p-1 text-ink-muted hover:text-accent"
								title="Preview"
							>
								<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
									<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 12a3 3 0 11-6 0 3 3 0 016 0z" />
									<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M2.458 12C3.732 7.943 7.523 5 12 5c4.478 0 8.268 2.943 9.542 7-1.274 4.057-5.064 7-9.542 7-4.477 0-8.268-2.943-9.542-7z" />
								</svg>
							</button>
						{/if}
						<button
							type="button"
							onclick={() => onMetadata(pane, item)}
							class="p-1 text-ink-muted hover:text-ink"
							title="Metadata"
						>
							<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
							</svg>
						</button>
						{#if dualPaneEnabled && otherPane?.currentRootId && auth.isAuthenticated}
							<button
								type="button"
								onclick={() =>
									pane.currentRootId &&
									otherPane?.currentRootId &&
									void files.transferItem(
										pane.currentRootId,
										item,
										otherPane.currentRootId,
										otherPane.currentPath,
										files.transferMode
									)}
								class="px-1.5 py-0.5 rounded text-[10px] font-semibold bg-accent/10 text-accent"
								title="Transfer to other pane"
							>
								{pane.paneId === 'left' ? '→' : '←'}
							</button>
						{/if}
					</div>
				</Card>
			{/each}
		</div>
	{/if}

	<!-- Footer -->
	<div class="flex items-center justify-between text-xs text-ink-muted px-1">
		<span>{pane.directoryCount} folders, {pane.fileCount} files</span>
		<span>Folder bytes: {formatBytes(pane.totalDirectorySizeBytes)}</span>
	</div>
</div>
