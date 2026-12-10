/**
 * Universal Remote File Access REST API Client.
 * Conforms to FR-FIL-001..008, FR-STR-001..007, NFR-SEC-001, NFR-SEC-004, AMB-03.
 */

import { api } from './client';
import type {
	BrowseDirectoryResponse,
	CopyFileRequest,
	CreateDirRequest,
	DeleteFileRequest,
	FileMetadataResponse,
	FileVersionRecord,
	RenameFileRequest,
	RestoreVersionRequest,
	SearchFilesResponse,
	TransferFileRequest,
	TransferFileResponse,
	UploadChunkResponse,
	UploadCommitResponse,
	UploadInitRequest,
	UploadInitResponse
} from '$lib/types/files';

export const filesApi = {
	/**
	 * Browses directory contents at the specified virtual path.
	 */
	async browseDirectory(rootId: string, path = '/'): Promise<BrowseDirectoryResponse> {
		const params = new URLSearchParams({
			root_id: rootId,
			path
		});
		return api.get<BrowseDirectoryResponse>(`/api/v1/files/browse?${params.toString()}`);
	},

	/**
	 * Retrieves file metadata and BLAKE3 cryptographic checksum.
	 */
	async getFileMetadata(rootId: string, path: string): Promise<FileMetadataResponse> {
		const params = new URLSearchParams({
			root_id: rootId,
			path
		});
		return api.get<FileMetadataResponse>(`/api/v1/files/metadata?${params.toString()}`);
	},

	/**
	 * Constructs the authorized download/preview URL for line-rate file streaming.
	 */
	getDownloadUrl(rootId: string, path: string, inline = false): string {
		const params = new URLSearchParams({
			root_id: rootId,
			path
		});
		if (inline) {
			params.set('inline', 'true');
		}
		return `/api/v1/files/download?${params.toString()}`;
	},

	/**
	 * Initializes an isolated chunked upload session staged in .umh-staging.
	 */
	async initUpload(data: UploadInitRequest): Promise<UploadInitResponse> {
		return api.post<UploadInitResponse>('/api/v1/files/upload/init', data);
	},

	/**
	 * Uploads a raw binary byte chunk to an in-flight staging session.
	 */
	async uploadChunk(
		uploadId: string,
		chunkIndex: number,
		offset: number,
		chunk: BodyInit
	): Promise<UploadChunkResponse> {
		const params = new URLSearchParams({ offset: offset.toString() });
		return api.putRaw<UploadChunkResponse>(
			`/api/v1/files/upload/${encodeURIComponent(uploadId)}/chunk/${chunkIndex}?${params.toString()}`,
			chunk
		);
	},

	/**
	 * Atomically commits a completed chunked staging upload.
	 */
	async commitUpload(uploadId: string): Promise<UploadCommitResponse> {
		return api.post<UploadCommitResponse>(
			`/api/v1/files/upload/${encodeURIComponent(uploadId)}/commit`
		);
	},

	/**
	 * Aborts and purges an in-flight upload session from .umh-staging.
	 */
	async abortUpload(uploadId: string): Promise<{ status: string; upload_id: string }> {
		return api.delete<{ status: string; upload_id: string }>(
			`/api/v1/files/upload/${encodeURIComponent(uploadId)}`
		);
	},

	/**
	 * Creates a new directory beneath a storage root.
	 */
	async createDirectory(data: CreateDirRequest): Promise<{ status: string; path: string }> {
		return api.post<{ status: string; path: string }>('/api/v1/files/mkdir', data);
	},

	/**
	 * Deletes a file or directory.
	 */
	async deleteEntry(data: DeleteFileRequest): Promise<{ status: string; path: string }> {
		return api.request<{ status: string; path: string }>('/api/v1/files/delete', {
			method: 'DELETE',
			body: JSON.stringify(data)
		});
	},

	/**
	 * Renames or moves a file or directory within root containment.
	 */
	async renameEntry(data: RenameFileRequest): Promise<{ status: string; from: string; to: string }> {
		return api.post<{ status: string; from: string; to: string }>('/api/v1/files/rename', data);
	},

	/**
	 * Copies a file within root containment.
	 */
	async copyEntry(data: CopyFileRequest): Promise<{ status: string; from: string; to: string }> {
		return api.post<{ status: string; from: string; to: string }>('/api/v1/files/copy', data);
	},

	/**
	 * Copies or moves a file or directory across folders or enrolled storage roots.
	 */
	async transferFile(data: TransferFileRequest): Promise<TransferFileResponse> {
		return api.post<TransferFileResponse>('/api/v1/files/transfer', data);
	},

	/**
	 * Lists historical revisions archived in .umh-versions.
	 */
	async listVersions(rootId: string, path: string): Promise<FileVersionRecord[]> {
		const params = new URLSearchParams({
			root_id: rootId,
			path
		});
		return api.get<FileVersionRecord[]>(`/api/v1/files/versions?${params.toString()}`);
	},

	/**
	 * Restores a historical version into active production.
	 */
	async restoreVersion(data: RestoreVersionRequest): Promise<{ status: string; path: string; size_bytes: number; version_timestamp_ms: number }> {
		return api.post<{ status: string; path: string; size_bytes: number; version_timestamp_ms: number }>(
			'/api/v1/files/versions/restore',
			data
		);
	},

	/**
	 * Searches files recursively across directory trees.
	 */
	async searchFiles(
		query: string,
		options: { rootId?: string; extension?: string; limit?: number } = {}
	): Promise<SearchFilesResponse> {
		const params = new URLSearchParams({ q: query });
		if (options.rootId) params.set('root_id', options.rootId);
		if (options.extension) params.set('extension', options.extension);
		if (options.limit) params.set('limit', options.limit.toString());
		return api.get<SearchFilesResponse>(`/api/v1/files/search?${params.toString()}`);
	}
};
