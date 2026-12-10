/**
 * Expiring, Password-Protected Share Links domain types (`Subphase 5.1.2`).
 */

export type ShareEntryKind = 'file' | 'folder';
export type ShareLinkStatus = 'active' | 'expired' | 'exhausted' | 'revoked';

export interface ShareLinkView {
	share_id: string;
	token: string;
	share_url: string;
	root_id: string;
	vfs_path: string;
	entry_kind: ShareEntryKind;
	target_name: string;
	label?: string | null;
	created_by_account_id: string;
	has_password: boolean;
	max_downloads?: number | null;
	download_count: number;
	remaining_downloads?: number | null;
	created_at_epoch_secs: number;
	expires_at_epoch_secs?: number | null;
	revoked_at_epoch_secs?: number | null;
	status: ShareLinkStatus;
}

export interface CreateShareLinkRequest {
	root_id: string;
	path: string;
	password?: string | null;
	expires_in_hours?: number | null;
	expires_at_epoch_secs?: number | null;
	max_downloads?: number | null;
	label?: string | null;
}

export interface ShareSettingsPayload {
	public_shares_enabled: boolean;
}

export interface PublicSharedChildEntry {
	name: string;
	relative_path: string;
	file_type: 'file' | 'directory';
	size_bytes: number;
	mime_type?: string | null;
}

export interface PublicShareInfoResponse {
	target_name: string;
	entry_kind: ShareEntryKind;
	label?: string | null;
	size_bytes?: number | null;
	mime_type?: string | null;
	requires_password: boolean;
	unlocked: boolean;
	expires_at_epoch_secs?: number | null;
	remaining_downloads?: number | null;
	entries: PublicSharedChildEntry[];
}
