/**
 * Svelte 5 Runes Reactive Dual-Pane Remote Files Store (`Subphase 5.1.1`).
 * Conforms to FR-FIL-001..008, FR-STR-001..007, NFR-SEC-001, NFR-SEC-004, AMB-03.
 */

import { filesApi } from '$lib/api/files';
import { api } from '$lib/api/client';
import { storage } from '$lib/stores/storage.svelte';
import { toast } from '$lib/stores/toast.svelte';
import type {
	ActiveUploadProgress,
	BreadcrumbItem,
	FileItemView,
	TransferFileResponse,
	TransferMode
} from '$lib/types/files';

export type PaneId = 'left' | 'right';

export interface DragTransferPayload {
	sourcePaneId: PaneId;
	sourceRootId: string;
	item: FileItemView;
}

export class ExplorerPaneState {
	readonly paneId: PaneId;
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
	selectedPaths = $state<string[]>([]);
	isBatchOperating = $state<boolean>(false);

	constructor(paneId: PaneId) {
		this.paneId = paneId;
	}

	selectedSet = $derived.by(() => new Set(this.selectedPaths));
	selectedEntries = $derived.by(() =>
		this.filteredEntries.filter((e) => this.selectedSet.has(e.path))
	);
	isAllSelected = $derived.by(
		() =>
			this.filteredEntries.length > 0 &&
			this.filteredEntries.every((e) => this.selectedSet.has(e.path))
	);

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

	filteredEntries = $derived.by<FileItemView[]>(() => {
		let list = this.entries;
		if (this.searchFilter.trim()) {
			const q = this.searchFilter.toLowerCase().trim();
			list = list.filter((item) => item.name.toLowerCase().includes(q));
		}

		return [...list].sort((a, b) => {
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

	public async deleteSelected(skipRefresh = false): Promise<void> {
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
			if (!skipRefresh) {
				await this.refresh();
			}
		} finally {
			this.isBatchOperating = false;
		}
	}
}

class FilesStore {
	readonly leftPane = new ExplorerPaneState('left');
	readonly rightPane = new ExplorerPaneState('right');

	dualPaneEnabled = $state<boolean>(false);
	activePaneId = $state<PaneId>('left');
	transferMode = $state<TransferMode>('move');
	isTransferring = $state<boolean>(false);
	activeDrag = $state<DragTransferPayload | null>(null);
	activeUploads = $state<ActiveUploadProgress[]>([]);

	get activePane(): ExplorerPaneState {
		return this.activePaneId === 'right' && this.dualPaneEnabled ? this.rightPane : this.leftPane;
	}

	public getPane(id: PaneId): ExplorerPaneState {
		return id === 'right' ? this.rightPane : this.leftPane;
	}

	public setActivePane(id: PaneId): void {
		this.activePaneId = id;
	}

	public toggleDualPane(enabled?: boolean): void {
		this.dualPaneEnabled = enabled ?? !this.dualPaneEnabled;
		if (!this.dualPaneEnabled) {
			this.activePaneId = 'left';
		} else if (!this.rightPane.currentRootId && storage.roots.length > 0) {
			const preferred =
				storage.roots.find((r) => r.root_id !== this.leftPane.currentRootId && r.status === 'Active') ??
				storage.roots.find((r) => r.status === 'Active') ??
				storage.roots[0];
			if (preferred) {
				void this.rightPane.navigateTo(preferred.root_id, '/').catch(() => {});
			}
		}
	}

	// Backward-compatible primary-pane accessors used by single-pane modals and unit tests
	get currentRootId() {
		return this.activePane.currentRootId;
	}
	set currentRootId(val: string | null) {
		this.activePane.currentRootId = val;
	}
	get currentPath() {
		return this.activePane.currentPath;
	}
	set currentPath(val: string) {
		this.activePane.currentPath = val;
	}
	get entries() {
		return this.activePane.entries;
	}
	set entries(val: FileItemView[]) {
		this.activePane.entries = val;
	}
	get parentPath() {
		return this.activePane.parentPath;
	}
	set parentPath(val: string | null) {
		this.activePane.parentPath = val;
	}
	get isLoading() {
		return this.activePane.isLoading;
	}
	set isLoading(val: boolean) {
		this.activePane.isLoading = val;
	}
	get error() {
		return this.activePane.error;
	}
	set error(val: string | null) {
		this.activePane.error = val;
	}
	get viewMode() {
		return this.activePane.viewMode;
	}
	set viewMode(val: 'table' | 'grid') {
		this.activePane.viewMode = val;
	}
	get searchFilter() {
		return this.activePane.searchFilter;
	}
	set searchFilter(val: string) {
		this.activePane.searchFilter = val;
	}
	get sortBy() {
		return this.activePane.sortBy;
	}
	set sortBy(val: 'name' | 'size' | 'modified') {
		this.activePane.sortBy = val;
	}
	get sortAscending() {
		return this.activePane.sortAscending;
	}
	set sortAscending(val: boolean) {
		this.activePane.sortAscending = val;
	}
	get selectedPaths() {
		return this.activePane.selectedPaths;
	}
	set selectedPaths(val: string[]) {
		this.activePane.selectedPaths = val;
	}
	get isBatchOperating() {
		return this.activePane.isBatchOperating;
	}
	get selectedSet() {
		return this.activePane.selectedSet;
	}
	get selectedEntries() {
		return this.activePane.selectedEntries;
	}
	get isAllSelected() {
		return this.activePane.isAllSelected;
	}
	get breadcrumbs() {
		return this.activePane.breadcrumbs;
	}
	get filteredEntries() {
		return this.activePane.filteredEntries;
	}
	get directoryCount() {
		return this.activePane.directoryCount;
	}
	get fileCount() {
		return this.activePane.fileCount;
	}
	get totalDirectorySizeBytes() {
		return this.activePane.totalDirectorySizeBytes;
	}

	public setSort(field: 'name' | 'size' | 'modified') {
		this.activePane.setSort(field);
	}
	public navigateTo(rootId: string, path = '/') {
		return this.activePane.navigateTo(rootId, path);
	}
	public navigateUp() {
		return this.activePane.navigateUp();
	}
	public refresh() {
		return this.activePane.refresh();
	}
	public createDirectory(name: string) {
		return this.activePane.createDirectory(name);
	}
	public deleteEntry(entryPath: string, recursive = true) {
		return this.activePane.deleteEntry(entryPath, recursive);
	}
	public renameEntry(fromPath: string, toPath: string) {
		return this.activePane.renameEntry(fromPath, toPath);
	}
	public toggleSelection(entryPath: string) {
		this.activePane.toggleSelection(entryPath);
	}
	public toggleSelectAll() {
		this.activePane.toggleSelectAll();
	}
	public clearSelection() {
		this.activePane.clearSelection();
	}
	public downloadSelected() {
		return this.activePane.downloadSelected();
	}
	public async deleteSelected() {
		await this.activePane.deleteSelected(true);
		await this.refresh();
	}

	/**
	 * Executes cross-folder or cross-root file/directory transfer (copy or move) cleanly.
	 */
	public async transferItem(
		sourceRootId: string,
		item: FileItemView,
		destRootId: string,
		destFolderPath: string,
		mode: TransferMode = this.transferMode
	): Promise<TransferFileResponse | null> {
		const destRoot = storage.roots.find((r) => r.root_id === destRootId);
		if (destRoot && (destRoot.access_mode === 'ReadOnly' || destRoot.status === 'ReadOnlyLocked')) {
			toast.warning(
				'Read-Only Destination',
				`Cannot ${mode} "${item.name}" into read-only root "${destRoot.name}"`
			);
			return null;
		}
		if (mode === 'move') {
			const srcRoot = storage.roots.find((r) => r.root_id === sourceRootId);
			if (srcRoot && (srcRoot.access_mode === 'ReadOnly' || srcRoot.status === 'ReadOnlyLocked')) {
				toast.warning(
					'Read-Only Source',
					`Cannot move "${item.name}" out of read-only root "${srcRoot.name}". Switch to Copy mode.`
				);
				return null;
			}
		}

		const normalizedDestFolder = destFolderPath === '/' ? '' : destFolderPath.replace(/\/+$/, '');
		const destPath = `${normalizedDestFolder}/${item.name}`;

		if (sourceRootId === destRootId && item.path === destPath) {
			toast.info('Same Location', `"${item.name}" is already in ${destFolderPath}`);
			return null;
		}

		this.isTransferring = true;
		try {
			const res = await filesApi.transferFile({
				source_root_id: sourceRootId,
				source_path: item.path,
				dest_root_id: destRootId,
				dest_path: destPath,
				mode
			});
			const verb = mode === 'move' ? 'Moved' : 'Copied';
			toast.success(`${verb} "${item.name}"`, `Transferred to ${destPath}`);

			await Promise.allSettled([
				this.leftPane.currentRootId ? this.leftPane.refresh() : Promise.resolve(),
				this.rightPane.currentRootId ? this.rightPane.refresh() : Promise.resolve()
			]);
			return res;
		} catch (err: any) {
			const message = err?.message || `Failed to ${mode} "${item.name}"`;
			toast.danger('Transfer Failed', message);
			throw err;
		} finally {
			this.isTransferring = false;
			this.activeDrag = null;
		}
	}

	/**
	 * Chunked resumable file upload engine staged into .umh-staging (FR-FIL-004).
	 */
	public async uploadFile(file: File, targetPane?: ExplorerPaneState): Promise<void> {
		const pane = targetPane ?? this.activePane;
		if (!pane.currentRootId) {
			toast.warning('No Root Selected', 'Select a storage root before uploading files');
			return;
		}

		const destinationPath =
			pane.currentPath === '/' ? `/${file.name}` : `${pane.currentPath}/${file.name}`;
		const uploadId = `upl-${Date.now()}-${Math.random().toString(36).substring(2, 7)}`;
		const chunkSize = 4 * 1024 * 1024;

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
			const initRes = await filesApi.initUpload({
				root_id: pane.currentRootId,
				path: destinationPath,
				total_size_bytes: file.size,
				chunk_size_bytes: chunkSize
			});

			const serverUploadId = initRes.upload_id;
			let offset = 0;
			let chunkIndex = 0;

			while (offset < file.size) {
				const end = Math.min(offset + chunkSize, file.size);
				const chunkBlob = file.slice(offset, end);
				const chunkBuffer = await chunkBlob.arrayBuffer();

				await filesApi.uploadChunk(serverUploadId, chunkIndex, offset, chunkBuffer);

				offset = end;
				chunkIndex++;

				this.updateUploadProgress(uploadId, {
					uploaded_bytes: offset,
					percentage: file.size > 0 ? Math.round((offset / file.size) * 100) : 100
				});
			}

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

			await pane.refresh();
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

	public async uploadFiles(
		fileList: FileList | File[],
		concurrency = 2,
		targetPane?: ExplorerPaneState
	): Promise<void> {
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
					await this.uploadFile(current, targetPane);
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
}

export const files = new FilesStore();
