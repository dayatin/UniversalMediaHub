<script lang="ts">
	import { onMount } from 'svelte';
	import { files, type ExplorerPaneState } from '$lib/stores/files.svelte';
	import { storage } from '$lib/stores/storage.svelte';
	import { auth } from '$lib/stores/auth.svelte';
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import UploadDropzone from './UploadDropzone.svelte';
	import FilePane from './FilePane.svelte';
	import FilePreviewModal from './FilePreviewModal.svelte';
	import FileMetadataModal from './FileMetadataModal.svelte';
	import FileVersionsModal from './FileVersionsModal.svelte';
	import ShareLinkModal from './ShareLinkModal.svelte';
	import CreateFolderModal from './CreateFolderModal.svelte';
	import RenameFileModal from './RenameFileModal.svelte';
	import type { FileItemView } from '$lib/types/files';

	let isPreviewModalOpen = $state(false);
	let isMetadataModalOpen = $state(false);
	let isVersionsModalOpen = $state(false);
	let isShareModalOpen = $state(false);
	let isCreateFolderModalOpen = $state(false);
	let isRenameModalOpen = $state(false);
	let selectedItem = $state<FileItemView | null>(null);
	let modalRootId = $state<string | null>(null);

	onMount(() => {
		if (storage.roots.length === 0) {
			void storage.refresh().catch(() => {});
		}
	});

	$effect(() => {
		if (auth.isAuthenticated && storage.roots.length === 0 && !storage.isLoading) {
			void storage.refresh().catch(() => {});
		}
	});

	$effect(() => {
		if (storage.roots.length > 0 && !files.leftPane.currentRootId) {
			const firstActive = storage.roots.find((r) => r.status === 'Active') || storage.roots[0];
			void files.leftPane.navigateTo(firstActive.root_id, '/').catch(() => {});
		}
	});

	$effect(() => {
		if (files.dualPaneEnabled && storage.roots.length > 0 && !files.rightPane.currentRootId) {
			const preferred =
				storage.roots.find((r) => r.root_id !== files.leftPane.currentRootId && r.status === 'Active') ??
				storage.roots[0];
			if (preferred) {
				void files.rightPane.navigateTo(preferred.root_id, '/').catch(() => {});
			}
		}
	});

	function openPreview(pane: ExplorerPaneState, item: FileItemView) {
		files.setActivePane(pane.paneId);
		selectedItem = item;
		modalRootId = pane.currentRootId;
		isPreviewModalOpen = true;
	}

	function openMetadata(pane: ExplorerPaneState, item: FileItemView) {
		files.setActivePane(pane.paneId);
		selectedItem = item;
		modalRootId = pane.currentRootId;
		isMetadataModalOpen = true;
	}

	function openVersions(pane: ExplorerPaneState, item: FileItemView) {
		files.setActivePane(pane.paneId);
		selectedItem = item;
		modalRootId = pane.currentRootId;
		isVersionsModalOpen = true;
	}

	function openShare(pane: ExplorerPaneState, item: FileItemView) {
		files.setActivePane(pane.paneId);
		selectedItem = item;
		modalRootId = pane.currentRootId;
		isShareModalOpen = true;
	}

	function openShareManager() {
		selectedItem = null;
		modalRootId = null;
		isShareModalOpen = true;
	}

	function openRename(pane: ExplorerPaneState, item: FileItemView) {
		files.setActivePane(pane.paneId);
		selectedItem = item;
		modalRootId = pane.currentRootId;
		isRenameModalOpen = true;
	}

	function openCreateFolder(pane: ExplorerPaneState) {
		files.setActivePane(pane.paneId);
		isCreateFolderModalOpen = true;
	}
</script>

<div class="flex flex-col gap-5">
	<!-- Explorer Header & Dual-Pane Controls -->
	<div class="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
		<div class="flex items-center gap-2.5">
			<div class="w-9 h-9 rounded-xl bg-amber-500/10 border border-amber-500/25 flex items-center justify-center text-status-warning">
				<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z" />
				</svg>
			</div>
			<div>
				<h2 class="text-xl sm:text-2xl font-bold tracking-tight text-ink flex flex-wrap items-center gap-2">
					Universal Remote Files
					<Badge variant="warning">Explorer / Finder</Badge>
				</h2>
				<p class="text-xs text-ink-muted">
					Side-by-side dual-pane drag-and-drop copy/move, inline PDF/Markdown/code preview, and resumable transfers
				</p>
			</div>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			{#if files.dualPaneEnabled}
				<div class="flex items-center rounded-xl bg-surface-elevated border border-edge p-0.5 text-xs">
					<button
						type="button"
						onclick={() => (files.transferMode = 'move')}
						class="px-2.5 py-1 rounded-lg font-medium transition-colors {files.transferMode === 'move' ? 'bg-accent text-accent-ink' : 'text-ink-muted hover:text-ink'}"
					>
						Drag: Move
					</button>
					<button
						type="button"
						onclick={() => (files.transferMode = 'copy')}
						class="px-2.5 py-1 rounded-lg font-medium transition-colors {files.transferMode === 'copy' ? 'bg-accent text-accent-ink' : 'text-ink-muted hover:text-ink'}"
					>
						Drag: Copy
					</button>
				</div>
			{/if}

			<Button
				variant={files.dualPaneEnabled ? 'primary' : 'outline'}
				size="sm"
				onclick={() => files.toggleDualPane()}
			>
				{files.dualPaneEnabled ? 'Dual Pane: On' : 'Dual Pane: Off'}
			</Button>

			<Button
				variant="ghost"
				size="sm"
				onclick={() => openShareManager()}
			>
				Share Links
			</Button>

			<Button
				variant="ghost"
				size="sm"
				onclick={() => (window.location.hash = '#storage')}
			>
				Storage Analytics
			</Button>
		</div>
	</div>

	<UploadDropzone />

	<!-- Single or Dual Side-by-Side Panes -->
	<div class="grid gap-4 {files.dualPaneEnabled ? 'grid-cols-1 xl:grid-cols-2' : 'grid-cols-1'}">
		<FilePane
			pane={files.leftPane}
			otherPane={files.dualPaneEnabled ? files.rightPane : null}
			dualPaneEnabled={files.dualPaneEnabled}
			onPreview={openPreview}
			onMetadata={openMetadata}
			onVersions={openVersions}
			onShare={openShare}
			onRename={openRename}
			onCreateFolder={openCreateFolder}
		/>

		{#if files.dualPaneEnabled}
			<FilePane
				pane={files.rightPane}
				otherPane={files.leftPane}
				dualPaneEnabled={files.dualPaneEnabled}
				onPreview={openPreview}
				onMetadata={openMetadata}
				onVersions={openVersions}
				onShare={openShare}
				onRename={openRename}
				onCreateFolder={openCreateFolder}
			/>
		{/if}
	</div>
</div>

<!-- Modals -->
<FilePreviewModal
	rootId={modalRootId}
	item={selectedItem}
	isOpen={isPreviewModalOpen}
	onClose={() => {
		isPreviewModalOpen = false;
	}}
	onInspectMetadata={(it) => {
		selectedItem = it;
		isMetadataModalOpen = true;
	}}
/>

<FileMetadataModal
	rootId={modalRootId ?? files.currentRootId}
	path={selectedItem?.path ?? null}
	isOpen={isMetadataModalOpen}
	onClose={() => {
		isMetadataModalOpen = false;
		selectedItem = null;
	}}
/>

<FileVersionsModal
	rootId={modalRootId ?? files.currentRootId}
	path={selectedItem?.path ?? null}
	isOpen={isVersionsModalOpen}
	onClose={() => {
		isVersionsModalOpen = false;
		selectedItem = null;
	}}
/>

<ShareLinkModal
	rootId={modalRootId}
	item={selectedItem}
	isOpen={isShareModalOpen}
	onClose={() => {
		isShareModalOpen = false;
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
