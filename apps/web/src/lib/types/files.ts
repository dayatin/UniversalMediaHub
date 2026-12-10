/**
 * Universal Remote File Access domain types and contracts.
 * Conforms to FR-FIL-001..008, FR-STR-001..007, NFR-SEC-001, NFR-SEC-004, AMB-03.
 */

export interface FileItemView {
	name: string;
	path: string;
	file_type: 'file' | 'directory';
	size_bytes: number;
	modified_epoch_secs: number;
	mime_type?: string | null;
	is_readonly: boolean;
}

export interface BrowseDirectoryResponse {
	root_id: string;
	current_path: string;
	parent_path?: string | null;
	entries: FileItemView[];
	total_count: number;
}

export interface FileMetadataResponse {
	root_id: string;
	path: string;
	name: string;
	file_type: 'file' | 'directory';
	size_bytes: number;
	modified_epoch_secs: number;
	blake3_hex?: string | null;
	mime_type?: string | null;
	is_readonly: boolean;
}

export interface UploadInitRequest {
	root_id: string;
	path: string;
	total_size_bytes: number;
	expected_blake3?: string | null;
	chunk_size_bytes?: number | null;
}

export interface UploadInitResponse {
	upload_id: string;
	root_id: string;
	path: string;
	chunk_size_bytes: number;
	total_size_bytes: number;
}

export interface UploadChunkResponse {
	upload_id: string;
	chunk_index: number;
	bytes_written: number;
	current_total_bytes: number;
}

export interface UploadCommitResponse {
	path: string;
	size_bytes: number;
	blake3_hex?: string | null;
	modified_epoch_secs: number;
}

export interface CreateDirRequest {
	root_id: string;
	path: string;
	recursive?: boolean;
}

export interface DeleteFileRequest {
	root_id: string;
	path: string;
	recursive?: boolean;
}

export interface RenameFileRequest {
	root_id: string;
	from_path: string;
	to_path: string;
}

export interface CopyFileRequest {
	root_id: string;
	from_path: string;
	to_path: string;
}

export type TransferMode = 'copy' | 'move';

export interface TransferFileRequest {
	source_root_id: string;
	source_path: string;
	dest_root_id: string;
	dest_path: string;
	mode: TransferMode;
}

export interface TransferFileResponse {
	status: 'copied' | 'moved';
	mode: TransferMode;
	source_root_id: string;
	from: string;
	dest_root_id: string;
	to: string;
	files_transferred: number;
	bytes_transferred: number;
}

export interface FileVersionRecord {
	target_vfs_path: string;
	version_timestamp_ms: number;
	archived_filename: string;
	size_bytes: number;
	blake3_hash: string;
}

export interface RestoreVersionRequest {
	root_id: string;
	path: string;
	version_timestamp_ms: number;
}

export interface SearchFilesResponse {
	query: string;
	total_matches: number;
	matches: FileItemView[];
}

export interface ActiveUploadProgress {
	upload_id: string;
	file_name: string;
	total_bytes: number;
	uploaded_bytes: number;
	percentage: number;
	status: 'staging' | 'committing' | 'completed' | 'failed' | 'aborted';
	error?: string | null;
}

export interface BreadcrumbItem {
	name: string;
	path: string;
}
