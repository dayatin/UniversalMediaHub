/**
 * Svelte 5 Runes Reactive Remote Files Store.
 * Conforms to FR-FIL-001..008, FR-STR-001..007, NFR-SEC-001, NFR-SEC-004, AMB-03.
 */

import { filesApi } from '$lib/api/files';
import { api } from '$lib/api/client';
import { toast } from '$lib/stores/toast.svelte';
import type {
	ActiveUploadProgress,
	BreadcrumbItem,
	FileItemView
} from '$lib/types/files';

class FilesStore {
	currentRootId = $state<string | null>(null);
	currentPath = $state<string>('/');
	entries = $state<FileItemView[]>([]);
	parentPath = $state<string | null>(null);
	isLoading = $state<boolean>(false);
	error = $state<string | null>(null);
	viewMode = $state<'table' | 'grid'>('table');
	searchFilter = $state<string>('');
	sortBy = $state<'name' | 'size' | 'modified'>('name');
	sortAscending = $state<boolean>(true);
	activeUploads = $state<ActiveUploadProgress[]>([]);
	selectedPaths = $state<string[]>([]);
	isBatchOperating = $state<boolean>(false);

	selectedSet = $derived.by(() => new Set(this.selectedPaths));
	selectedEntries = $derived.by(() =>
		this.filteredEntries.filter((e) => this.selectedSet.has(e.path))
	);
	isAllSelected = $derived.by(
		() =>
			this.filteredEntries.length > 0 &&
			this.filteredEntries.every((e) => this.selectedSet.has(e.path))
	);

	// Derived breadcrumbs navigation segments
	breadcrumbs = $derived.by<BreadcrumbItem[]>(() => {
		const segments = this.currentPath.split('/').filter(Boolean);
		const items: BreadcrumbItem[] = [{ name: 'Root', path: '/' }];
		let accumulated = '';
		for (const seg of segments) {
			accumulated += `/${seg}`;
			items.push({ name: seg, path: accumulated });
		}
		return items;
	});

	// Derived filtered & sorted directory entries
	filteredEntries = $derived.by<FileItemView[]>(() => {
		let list = this.entries;
		if (this.searchFilter.trim()) {
			const q = this.searchFilter.toLowerCase().trim();
			list = list.filter((item) => item.name.toLowerCase().includes(q));
		}

		return [...list].sort((a, b) => {
			// Directories always sorted before regular files
			if (a.file_type === 'directory' && b.file_type !== 'directory') return -1;
			if (a.file_type !== 'directory' && b.file_type === 'directory') return 1;

			let cmp = 0;
			if (this.sortBy === 'name') {
				cmp = a.name.toLowerCase().localeCompare(b.name.toLowerCase());
			} else if (this.sortBy === 'size') {
				cmp = a.size_bytes - b.size_bytes;
			} else if (this.sortBy === 'modified') {
				cmp = a.modified_epoch_secs - b.modified_epoch_secs;
			}

			return this.sortAscending ? cmp : -cmp;
		});
	});

	directoryCount = $derived<number>(
		this.entries.filter((e) => e.file_type === 'directory').length
	);

	fileCount = $derived<number>(this.entries.filter((e) => e.file_type === 'file').length);

	totalDirectorySizeBytes = $derived<number>(
		this.entries.reduce((acc, e) => acc + (e.file_type === 'file' ? e.size_bytes : 0), 0)
	);

	public setSort(field: 'name' | 'size' | 'modified') {
		if (this.sortBy === field) {
			this.sortAscending = !this.sortAscending;
		} else {
			this.sortBy = field;
			this.sortAscending = true;
		}
	}

	public async navigateTo(rootId: string, path = '/'): Promise<void> {
		this.currentRootId = rootId;
		this.currentPath = path;
		this.selectedPaths = [];
		this.isLoading = true;
		this.error = null;

		try {
			const res = await filesApi.browseDirectory(rootId, path);
			this.entries = res.entries;
			this.parentPath = res.parent_path ?? null;
		} catch (err: any) {
			const message = err.message || `Failed to browse directory "${path}"`;
			this.error = message;
			toast.danger('Directory Error', message);
			throw err;
		} finally {
			this.isLoading = false;
		}
	}

	public async navigateUp(): Promise<void> {
		if (this.currentRootId && this.parentPath) {
			await this.navigateTo(this.currentRootId, this.parentPath);
		}
	}

	public async refresh(): Promise<void> {
		if (this.currentRootId) {
			await this.navigateTo(this.currentRootId, this.currentPath);
		}
	}

	public async createDirectory(name: string): Promise<void> {
		if (!this.currentRootId) return;
		const targetPath =
			this.currentPath === '/' ? `/${name.trim()}` : `${this.currentPath}/${name.trim()}`;

		try {
			await filesApi.createDirectory({
				root_id: this.currentRootId,
				path: targetPath,
				recursive: true
			});
			toast.success('Folder Created', `Created folder "${name}"`);
			await this.refresh();
		} catch (err: any) {
			const message = err.message || 'Failed to create directory';
			toast.danger('Create Folder Failed', message);
			throw err;
		}
	}

	public async deleteEntry(entryPath: string, recursive = true): Promise<void> {
		if (!this.currentRootId) return;

		try {
			await filesApi.deleteEntry({
				root_id: this.currentRootId,
				path: entryPath,
				recursive
			});
			toast.info('Item Deleted', `Deleted "${entryPath}"`);
			await this.refresh();
		} catch (err: any) {
			const message = err.message || 'Failed to delete entry';
			toast.danger('Delete Failed', message);
			throw err;
		}
	}

	public async renameEntry(fromPath: string, toPath: string): Promise<void> {
		if (!this.currentRootId) return;

		try {
			await filesApi.renameEntry({
				root_id: this.currentRootId,
				from_path: fromPath,
				to_path: toPath
			});
			toast.success('Renamed Successfully', `Renamed to "${toPath}"`);
			await this.refresh();
		} catch (err: any) {
			const message = err.message || 'Failed to rename entry';
			toast.danger('Rename Failed', message);
			throw err;
		}
	}

	/**
	 * Chunked resumable file upload engine staged into .umh-staging (FR-FIL-004).
	 */
	public async uploadFile(file: File): Promise<void> {
		if (!this.currentRootId) {
			toast.warning('No Root Selected', 'Select a storage root before uploading files');
			return;
		}

		const destinationPath =
			this.currentPath === '/' ? `/${file.name}` : `${this.currentPath}/${file.name}`;
		const uploadId = `upl-${Date.now()}-${Math.random().toString(36).substring(2, 7)}`;
		const chunkSize = 4 * 1024 * 1024; // 4 MB slices

		const progressItem: ActiveUploadProgress = {
			upload_id: uploadId,
			file_name: file.name,
			total_bytes: file.size,
			uploaded_bytes: 0,
			percentage: 0,
			status: 'staging'
		};

		this.activeUploads = [...this.activeUploads, progressItem];

		try {
			// Step 1: Initialize upload staging session
			const initRes = await filesApi.initUpload({
				root_id: this.currentRootId,
				path: destinationPath,
				total_size_bytes: file.size,
				chunk_size_bytes: chunkSize
			});

			const serverUploadId = initRes.upload_id;
			let offset = 0;
			let chunkIndex = 0;

			// Step 2: Slice and iteratively upload chunks
			while (offset < file.size) {
				const end = Math.min(offset + chunkSize, file.size);
				const chunkBlob = file.slice(offset, end);
				const chunkBuffer = await chunkBlob.arrayBuffer();

				await filesApi.uploadChunk(serverUploadId, chunkIndex, offset, chunkBuffer);

				offset = end;
				chunkIndex++;

				// Update progress state
				this.updateUploadProgress(uploadId, {
					uploaded_bytes: offset,
					percentage: Math.round((offset / file.size) * 100)
				});
			}

			// Step 3: Atomic commit
			this.updateUploadProgress(uploadId, { status: 'committing' });
			const commitRes = await filesApi.commitUpload(serverUploadId);

			this.updateUploadProgress(uploadId, {
				status: 'completed',
				percentage: 100
			});

			toast.success(
				'Upload Complete',
				`Uploaded "${file.name}" (${(commitRes.size_bytes / (1024 * 1024)).toFixed(1)} MB)`
			);

			await this.refresh();
		} catch (err: any) {
			const message = err.message || 'Chunked upload failed';
			this.updateUploadProgress(uploadId, { status: 'failed', error: message });
			toast.danger('Upload Error', message);
			throw err;
		}
	}

	private updateUploadProgress(uploadId: string, updates: Partial<ActiveUploadProgress>) {
		this.activeUploads = this.activeUploads.map((item) =>
			item.upload_id === uploadId ? { ...item, ...updates } : item
		);
	}

	public dismissUpload(uploadId: string) {
		this.activeUploads = this.activeUploads.filter((u) => u.upload_id !== uploadId);
	}

	public toggleSelection(entryPath: string): void {
		if (this.selectedSet.has(entryPath)) {
			this.selectedPaths = this.selectedPaths.filter((p) => p !== entryPath);
		} else {
			this.selectedPaths = [...this.selectedPaths, entryPath];
		}
	}

	public toggleSelectAll(): void {
		if (this.isAllSelected) {
			this.selectedPaths = [];
		} else {
			this.selectedPaths = this.filteredEntries.map((e) => e.path);
		}
	}

	public clearSelection(): void {
		this.selectedPaths = [];
	}

	/**
	 * Executes bounded concurrent batch chunked uploads (`FR-FIL-004`).
	 */
	public async uploadFiles(fileList: FileList | File[], concurrency = 2): Promise<void> {
		const queue = Array.from(fileList);
		if (queue.length === 0) return;
		let index = 0;
		let failed = 0;
		const workerCount = Math.max(1, Math.min(concurrency, queue.length));

		const workers = Array.from({ length: workerCount }, async () => {
			while (index < queue.length) {
				const current = queue[index++];
				if (!current) continue;
				try {
					await this.uploadFile(current);
				} catch {
					failed++;
				}
			}
		});

		await Promise.all(workers);
		if (queue.length > 1) {
			const succeeded = queue.length - failed;
			if (failed === 0) {
				toast.success('Batch Upload Complete', `Uploaded ${succeeded} files cleanly`);
			} else {
				toast.warning('Batch Upload Finished', `${succeeded} succeeded, ${failed} failed`);
			}
		}
	}

	/**
	 * Downloads all selected regular files sequentially using bearer auth.
	 */
	public async downloadSelected(): Promise<void> {
		if (!this.currentRootId) return;
		const targets = this.selectedEntries.filter((e) => e.file_type === 'file');
		if (targets.length === 0) {
			toast.info('No Files Selected', 'Batch download supports files (folders skipped)');
			return;
		}

		this.isBatchOperating = true;
		let downloaded = 0;
		const token = api.getAccessToken();

		try {
			for (const item of targets) {
				const url = `${api.getBaseUrl()}${filesApi.getDownloadUrl(this.currentRootId, item.path)}`;
				const resp = await fetch(url, {
					headers: token ? { Authorization: `Bearer ${token}` } : {}
				});
				if (!resp.ok) continue;
				const blob = await resp.blob();
				if (typeof document !== 'undefined' && typeof URL.createObjectURL === 'function') {
					const objUrl = URL.createObjectURL(blob);
					const a = document.createElement('a');
					a.href = objUrl;
					a.download = item.name;
					document.body.appendChild(a);
					a.click();
					a.remove();
					URL.revokeObjectURL(objUrl);
				}
				downloaded++;
			}
			toast.success('Batch Download Complete', `Downloaded ${downloaded}/${targets.length} file(s)`);
		} catch (err: any) {
			toast.danger('Batch Download Error', err?.message || 'Failed to download selected files');
		} finally {
			this.isBatchOperating = false;
		}
	}

	/**
	 * Deletes all selected entries in batch and refreshes the current folder once.
	 */
	public async deleteSelected(): Promise<void> {
		if (!this.currentRootId || this.selectedPaths.length === 0) return;
		this.isBatchOperating = true;
		const targets = [...this.selectedPaths];
		let deleted = 0;

		try {
			for (const entryPath of targets) {
				try {
					await filesApi.deleteEntry({
						root_id: this.currentRootId,
						path: entryPath,
						recursive: true
					});
					deleted++;
				} catch {
					// Continue deleting remaining selected entries
				}
			}
			this.selectedPaths = [];
			toast.info('Batch Delete Complete', `Removed ${deleted}/${targets.length} item(s)`);
			await this.refresh();
		} finally {
			this.isBatchOperating = false;
		}
	}
}

export const files = new FilesStore();
