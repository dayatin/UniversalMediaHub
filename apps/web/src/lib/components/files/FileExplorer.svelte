<script lang="ts">
	import { onMount } from 'svelte';
	import { files } from '$lib/stores/files.svelte';
	import { storage, formatBytes } from '$lib/stores/storage.svelte';
	import { auth } from '$lib/stores/auth.svelte';
	import { filesApi } from '$lib/api/files';
	import Button from '$lib/components/Button.svelte';
	import Card from '$lib/components/Card.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import UploadDropzone from './UploadDropzone.svelte';
	import FileMetadataModal from './FileMetadataModal.svelte';
	import FileVersionsModal from './FileVersionsModal.svelte';
	import CreateFolderModal from './CreateFolderModal.svelte';
	import RenameFileModal from './RenameFileModal.svelte';
	import type { FileItemView } from '$lib/types/files';

	let fileInputRef = $state<HTMLInputElement | null>(null);

	// Modals State
	let isMetadataModalOpen = $state(false);
	let isVersionsModalOpen = $state(false);
	let isCreateFolderModalOpen = $state(false);
	let isRenameModalOpen = $state(false);
	let selectedItem = $state<FileItemView | null>(null);

	onMount(() => {
		if (storage.roots.length === 0) {
			void storage.refresh().catch(() => {});
		}
	});

	// Synchronize with active storage roots
	$effect(() => {
		if (storage.roots.length > 0 && !files.currentRootId) {
			const firstActive = storage.roots.find((r) => r.status === 'Active') || storage.roots[0];
			files.navigateTo(firstActive.root_id, '/');
		}
	});

	function handleRootChange(e: Event) {
		const target = e.target as HTMLSelectElement;
		if (target.value) {
			files.navigateTo(target.value, '/');
		}
	}

	function handleItemClick(item: FileItemView) {
		if (item.file_type === 'directory') {
			if (files.currentRootId) {
				files.navigateTo(files.currentRootId, item.path);
			}
		} else {
			openMetadata(item);
		}
	}

	function openMetadata(item: FileItemView) {
		selectedItem = item;
		isMetadataModalOpen = true;
	}

	function openVersions(item: FileItemView) {
		selectedItem = item;
		isVersionsModalOpen = true;
	}

	function openRename(item: FileItemView) {
		selectedItem = item;
		isRenameModalOpen = true;
	}

	async function handleDelete(item: FileItemView) {
		const label = item.file_type === 'directory' ? 'folder' : 'file';
		if (confirm(`Are you sure you want to delete ${label} "${item.name}"?`)) {
			await files.deleteEntry(item.path, true);
		}
	}

	function triggerUpload() {
		fileInputRef?.click();
	}

	function handleFileInput(e: Event) {
		const target = e.target as HTMLInputElement;
		if (target.files && target.files.length > 0) {
			for (const file of Array.from(target.files)) {
				files.uploadFile(file).catch(() => {});
			}
			target.value = '';
		}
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

<div class="flex flex-col gap-6">
	<!-- Hidden Native File Input -->
	<input
		bind:this={fileInputRef}
		type="file"
		multiple
		class="hidden"
		onchange={handleFileInput}
	/>

	<!-- Section Header -->
	<div class="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
		<div class="flex items-center gap-2.5">
			<div class="w-9 h-9 rounded-xl bg-amber-500/10 border border-amber-500/20 flex items-center justify-center text-amber-400">
				<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z" />
				</svg>
			</div>
			<div>
				<h2 class="text-2xl font-bold tracking-tight text-white flex items-center gap-2">
					Universal Remote Files
					<Badge variant="warning">Virtual Filesystem</Badge>
				</h2>
				<p class="text-xs text-gray-400">
					Virtual directory tree explorer, chunked resumable upload staging in .umh-staging, and line-rate downloads
				</p>
			</div>
		</div>

		<!-- Root Selector Dropdown -->
		<div class="flex items-center gap-2 w-full sm:w-auto">
			<label for="root-select" class="text-xs text-gray-400 whitespace-nowrap">Storage Root:</label>
			<select
				id="root-select"
				value={files.currentRootId || ''}
				onchange={handleRootChange}
				class="px-3 py-1.5 rounded-xl bg-gray-800/80 border border-gray-700 text-xs text-white focus:outline-none focus:border-blue-500 max-w-xs truncate"
			>
				{#if storage.roots.length === 0}
					<option value="">No roots available (Enroll in Storage Studio)</option>
				{:else}
					{#each storage.roots as root}
						<option value={root.root_id}>
							{root.name} ({root.status}) — {root.canonical_host_path}
						</option>
					{/each}
				{/if}
			</select>
		</div>
	</div>

	<!-- Upload Dropzone & Progress Region -->
	<UploadDropzone />

	<!-- Breadcrumb Navigation Bar & Actions Toolbar -->
	<Card class="flex flex-col gap-3 p-3 bg-gray-900/60">
		<div class="flex flex-wrap items-center justify-between gap-3">
			<!-- Breadcrumb trail -->
			<nav class="flex items-center gap-1.5 text-xs overflow-x-auto py-1 max-w-full" aria-label="Breadcrumb">
				<Button
					variant="ghost"
					size="sm"
					onclick={() => files.navigateUp()}
					disabled={!files.parentPath}
					title="Go to parent directory"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 10l7-7m0 0l7 7m-7-7v18" />
					</svg>
				</Button>

				{#each files.breadcrumbs as b, idx}
					{#if idx > 0}
						<span class="text-gray-600">/</span>
					{/if}
					<button
						type="button"
						onclick={() => files.currentRootId && files.navigateTo(files.currentRootId, b.path)}
						class="px-2 py-1 rounded-lg text-xs font-medium transition-colors {idx === files.breadcrumbs.length - 1
							? 'text-white bg-gray-800/80 font-bold'
							: 'text-gray-400 hover:text-white hover:bg-gray-800/40'}"
					>
						{b.name}
					</button>
				{/each}
			</nav>

			<!-- Action Buttons -->
			<div class="flex items-center gap-2">
				{#if auth.isAuthenticated}
					<Button variant="secondary" size="sm" onclick={() => (isCreateFolderModalOpen = true)}>
						<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
						</svg>
						New Folder
					</Button>

					<Button variant="primary" size="sm" onclick={triggerUpload}>
						<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M7 16a4 4 0 01-.88-7.903A5 5 0 1115.9 6L16 6a5 5 0 011 9.9M15 13l-3-3m0 0l-3 3m3-3v12" />
						</svg>
						Upload
					</Button>
				{/if}

				<Button variant="ghost" size="sm" onclick={() => files.refresh()} loading={files.isLoading}>
					<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
					</svg>
				</Button>

				<!-- View Mode Toggle -->
				<div class="flex items-center rounded-lg bg-gray-800/80 border border-gray-700/80 p-0.5">
					<button
						type="button"
						onclick={() => (files.viewMode = 'table')}
						aria-label="Table View"
						class="p-1 rounded text-xs transition-colors {files.viewMode === 'table' ? 'bg-blue-600 text-white' : 'text-gray-400 hover:text-white'}"
					>
						<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6h16M4 10h16M4 14h16M4 18h16" />
						</svg>
					</button>
					<button
						type="button"
						onclick={() => (files.viewMode = 'grid')}
						aria-label="Grid View"
						class="p-1 rounded text-xs transition-colors {files.viewMode === 'grid' ? 'bg-blue-600 text-white' : 'text-gray-400 hover:text-white'}"
					>
						<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z" />
						</svg>
					</button>
				</div>
			</div>
		</div>

		<!-- Search filter -->
		<div class="relative w-full pt-1">
			<svg class="w-3.5 h-3.5 text-gray-500 absolute left-3 top-1/2 -translate-y-1/2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
				<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
			</svg>
			<input
				type="text"
				bind:value={files.searchFilter}
				placeholder="Filter items in current folder..."
				class="w-full pl-9 pr-4 py-1.5 rounded-lg bg-gray-800/40 border border-gray-700/60 text-xs text-white placeholder-gray-500 focus:outline-none focus:border-blue-500"
			/>
		</div>
	</Card>

	<!-- Main Directory Content Presentation -->
	{#if files.isLoading && files.entries.length === 0}
		<div class="py-20 flex flex-col items-center justify-center gap-3 text-gray-400">
			<div class="w-8 h-8 rounded-full border-2 border-amber-500 border-t-transparent animate-spin"></div>
			<span class="text-xs">Reading virtual directory tree...</span>
		</div>
	{:else if storage.roots.length === 0}
		<Card class="flex flex-col items-center justify-center gap-4 py-20 text-center">
			<div class="w-16 h-16 rounded-2xl bg-amber-500/10 border border-amber-500/20 flex items-center justify-center text-amber-400">
				<svg class="w-8 h-8" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4m0 5c0 2.21-3.582 4-8 4s-8-1.79-8-4" />
				</svg>
			</div>
			<div class="flex flex-col gap-1 max-w-sm">
				<h3 class="text-lg font-bold text-white">No Storage Volumes Mounted</h3>
				<p class="text-xs text-gray-400 leading-relaxed">
					No host storage roots have been enrolled yet. Enroll a storage volume in Storage Studio to start uploading, browsing, and managing files.
				</p>
			</div>
			<Button variant="primary" onclick={() => (window.location.hash = '#storage')}>
				Open Storage Studio
			</Button>
		</Card>
	{:else if files.filteredEntries.length === 0}
		<Card class="flex flex-col items-center justify-center gap-4 py-20 text-center">
			<div class="w-16 h-16 rounded-2xl bg-gray-800 border border-gray-700 flex items-center justify-center text-gray-500">
				<svg class="w-8 h-8" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z" />
				</svg>
			</div>
			<div class="flex flex-col gap-1 max-w-sm">
				<h3 class="text-lg font-bold text-white">This Folder is Empty</h3>
				<p class="text-xs text-gray-400 leading-relaxed">
					{#if files.searchFilter}
						No items matched "{files.searchFilter}". Try clearing your search query.
					{:else}
						Upload files directly by dragging them here, or create a subfolder.
					{/if}
				</p>
			</div>
			{#if auth.isAuthenticated && !files.searchFilter}
				<div class="flex items-center gap-3">
					<Button variant="primary" onclick={triggerUpload}>Upload Files</Button>
					<Button variant="outline" onclick={() => (isCreateFolderModalOpen = true)}>New Folder</Button>
				</div>
			{/if}
		</Card>
	{:else if files.viewMode === 'table'}
		<!-- Table View -->
		<Card class="p-0 overflow-hidden border-gray-800">
			<div class="overflow-x-auto">
				<table class="w-full text-left text-xs text-gray-300">
					<thead class="bg-gray-950/80 border-b border-gray-800 text-[11px] uppercase tracking-wider text-gray-400">
						<tr>
							<th class="py-3 px-4 font-semibold cursor-pointer select-none hover:text-white" onclick={() => files.setSort('name')}>
								Name {files.sortBy === 'name' ? (files.sortAscending ? '↑' : '↓') : ''}
							</th>
							<th class="py-3 px-4 font-semibold cursor-pointer select-none hover:text-white" onclick={() => files.setSort('size')}>
								Size {files.sortBy === 'size' ? (files.sortAscending ? '↑' : '↓') : ''}
							</th>
							<th class="py-3 px-4 font-semibold cursor-pointer select-none hover:text-white" onclick={() => files.setSort('modified')}>
								Modified {files.sortBy === 'modified' ? (files.sortAscending ? '↑' : '↓') : ''}
							</th>
							<th class="py-3 px-4 font-semibold">Type</th>
							<th class="py-3 px-4 text-right font-semibold">Actions</th>
						</tr>
					</thead>
					<tbody class="divide-y divide-gray-800/60">
						{#each files.filteredEntries as item (item.path)}
							<tr class="hover:bg-gray-800/40 transition-colors group">
								<!-- Name -->
								<td class="py-3 px-4">
									<button
										type="button"
										onclick={() => handleItemClick(item)}
										class="flex items-center gap-2.5 text-left font-medium text-white hover:text-blue-400 transition-colors max-w-md truncate"
									>
										<svg class="w-4 h-4 flex-shrink-0 {item.file_type === 'directory' ? 'text-amber-400' : 'text-blue-400'}" fill="none" stroke="currentColor" viewBox="0 0 24 24">
											<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d={getFileIcon(item)} />
										</svg>
										<span class="truncate">{item.name}</span>
									</button>
								</td>

								<!-- Size -->
								<td class="py-3 px-4 text-gray-400 font-mono">
									{item.file_type === 'directory' ? '—' : formatBytes(item.size_bytes)}
								</td>

								<!-- Modified -->
								<td class="py-3 px-4 text-gray-400 whitespace-nowrap">
									{item.modified_epoch_secs > 0 ? new Date(item.modified_epoch_secs * 1000).toLocaleDateString() : '—'}
								</td>

								<!-- Type -->
								<td class="py-3 px-4">
									<Badge variant={item.file_type === 'directory' ? 'warning' : 'neutral'} size="sm">
										{item.file_type === 'directory' ? 'Folder' : item.mime_type?.split('/')[1] || 'File'}
									</Badge>
								</td>

								<!-- Actions -->
								<td class="py-3 px-4 text-right whitespace-nowrap">
									<div class="flex items-center justify-end gap-1">
										{#if item.file_type === 'file'}
											<!-- Download Action -->
											<a
												href={files.currentRootId ? filesApi.getDownloadUrl(files.currentRootId, item.path) : '#'}
												download={item.name}
												class="p-1.5 rounded-lg text-gray-400 hover:text-white hover:bg-gray-800 transition-colors"
												title="Download File"
											>
												<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
													<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-4l-4 4m0 0l-4-4m4 4V4" />
												</svg>
											</a>

											<!-- Revisions Action (.umh-versions) -->
											<button
												type="button"
												onclick={() => openVersions(item)}
												class="p-1.5 rounded-lg text-gray-400 hover:text-white hover:bg-gray-800 transition-colors"
												title="Historical Revisions (.umh-versions)"
											>
												<svg class="w-4 h-4 text-amber-400" fill="none" stroke="currentColor" viewBox="0 0 24 24">
													<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z" />
												</svg>
											</button>
										{/if}

										<!-- Inspect Metadata & BLAKE3 Hash -->
										<button
											type="button"
											onclick={() => openMetadata(item)}
											class="p-1.5 rounded-lg text-gray-400 hover:text-white hover:bg-gray-800 transition-colors"
											title="Inspect Metadata & BLAKE3 Hash"
										>
											<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
												<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
											</svg>
										</button>

										{#if auth.isAuthenticated}
											<!-- Rename -->
											<button
												type="button"
												onclick={() => openRename(item)}
												class="p-1.5 rounded-lg text-gray-400 hover:text-white hover:bg-gray-800 transition-colors"
												title="Rename"
											>
												<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
													<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z" />
												</svg>
											</button>

											<!-- Delete -->
											<button
												type="button"
												onclick={() => handleDelete(item)}
												class="p-1.5 rounded-lg text-gray-400 hover:text-red-400 hover:bg-gray-800 transition-colors"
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
		<!-- Grid View -->
		<div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-4">
			{#each files.filteredEntries as item (item.path)}
				<Card
					hover={true}
					class="p-4 flex flex-col justify-between gap-3 text-center group cursor-pointer border-gray-800/80 bg-gray-900/60"
				>
					<button
						type="button"
						onclick={() => handleItemClick(item)}
						class="flex flex-col items-center gap-2 w-full text-left"
					>
						<div class="w-12 h-12 rounded-xl {item.file_type === 'directory' ? 'bg-amber-500/10 text-amber-400' : 'bg-blue-500/10 text-blue-400'} flex items-center justify-center transition-transform group-hover:scale-105">
							<svg class="w-6 h-6" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d={getFileIcon(item)} />
							</svg>
						</div>

						<span class="text-xs font-semibold text-white tracking-tight truncate w-full group-hover:text-blue-400 transition-colors" title={item.name}>
							{item.name}
						</span>

						<span class="text-[11px] text-gray-400">
							{item.file_type === 'directory' ? 'Folder' : formatBytes(item.size_bytes)}
						</span>
					</button>

					<!-- Quick actions bottom bar -->
					<div class="flex items-center justify-center gap-1 pt-2 border-t border-gray-800 opacity-80 group-hover:opacity-100 transition-opacity">
						{#if item.file_type === 'file'}
							<a
								href={files.currentRootId ? filesApi.getDownloadUrl(files.currentRootId, item.path) : '#'}
								download={item.name}
								class="p-1 text-gray-400 hover:text-white"
								title="Download"
							>
								<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
									<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-4l-4 4m0 0l-4-4m4 4V4" />
								</svg>
							</a>
						{/if}
						<button
							type="button"
							onclick={() => openMetadata(item)}
							class="p-1 text-gray-400 hover:text-white"
							title="Metadata"
						>
							<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
							</svg>
						</button>
						{#if auth.isAuthenticated}
							<button
								type="button"
								onclick={() => handleDelete(item)}
								class="p-1 text-gray-400 hover:text-red-400"
								title="Delete"
							>
								<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
									<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />
								</svg>
							</button>
						{/if}
					</div>
				</Card>
			{/each}
		</div>
	{/if}

	<!-- Directory Summary Footer -->
	<div class="flex items-center justify-between text-xs text-gray-500 px-1">
		<span>{files.directoryCount} folders, {files.fileCount} files</span>
		<span>Total: {formatBytes(files.totalDirectorySizeBytes)}</span>
	</div>
</div>

<!-- Modals -->
<FileMetadataModal
	rootId={files.currentRootId}
	path={selectedItem?.path ?? null}
	isOpen={isMetadataModalOpen}
	onClose={() => {
		isMetadataModalOpen = false;
		selectedItem = null;
	}}
/>

<FileVersionsModal
	rootId={files.currentRootId}
	path={selectedItem?.path ?? null}
	isOpen={isVersionsModalOpen}
	onClose={() => {
		isVersionsModalOpen = false;
		selectedItem = null;
	}}
/>

<CreateFolderModal
	isOpen={isCreateFolderModalOpen}
	onClose={() => (isCreateFolderModalOpen = false)}
/>

<RenameFileModal
	item={selectedItem}
	isOpen={isRenameModalOpen}
	onClose={() => {
		isRenameModalOpen = false;
		selectedItem = null;
	}}
/>
