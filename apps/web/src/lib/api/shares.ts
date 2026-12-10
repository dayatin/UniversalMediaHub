/**
 * Expiring Share Links REST Client (`Subphase 5.1.2`).
 */

import { api } from './client';
import type {
	CreateShareLinkRequest,
	PublicShareInfoResponse,
	ShareLinkView,
	ShareSettingsPayload
} from '$lib/types/shares';

export const sharesApi = {
	async listShares(options: { rootId?: string; path?: string } = {}): Promise<ShareLinkView[]> {
		const params = new URLSearchParams();
		if (options.rootId) params.set('root_id', options.rootId);
		if (options.path) params.set('path', options.path);
		const qs = params.toString();
		return api.get<ShareLinkView[]>(`/api/v1/shares${qs ? `?${qs}` : ''}`);
	},

	async createShare(data: CreateShareLinkRequest): Promise<ShareLinkView> {
		return api.post<ShareLinkView>('/api/v1/shares', data);
	},

	async revokeShare(shareId: string): Promise<{ revoked: boolean; share: ShareLinkView }> {
		return api.delete<{ revoked: boolean; share: ShareLinkView }>(
			`/api/v1/shares/${encodeURIComponent(shareId)}`
		);
	},

	async getAdminShareSettings(): Promise<ShareSettingsPayload> {
		return api.get<ShareSettingsPayload>('/api/v1/admin/shares/settings');
	},

	async updateAdminShareSettings(enabled: boolean): Promise<ShareSettingsPayload> {
		return api.put<ShareSettingsPayload>('/api/v1/admin/shares/settings', {
			public_shares_enabled: enabled
		});
	},

	async getPublicShareInfo(
		token: string,
		options: { unlockTicket?: string | null; path?: string } = {}
	): Promise<PublicShareInfoResponse> {
		const params = new URLSearchParams();
		if (options.path) params.set('path', options.path);
		const qs = params.toString();
		const headers: Record<string, string> = {};
		if (options.unlockTicket) headers['X-Share-Unlock'] = options.unlockTicket;
		const res = await fetch(
			`${api.getBaseUrl()}/api/v1/public/shares/${encodeURIComponent(token)}${qs ? `?${qs}` : ''}`,
			{ headers }
		);
		const body = await res.json().catch(() => ({}));
		if (!res.ok) {
			const msg = body?.error?.message || `HTTP ${res.status}`;
			const err: any = new Error(msg);
			err.status = res.status;
			err.code = body?.error?.code;
			throw err;
		}
		return body as PublicShareInfoResponse;
	},

	async unlockPublicShare(
		token: string,
		password: string
	): Promise<{ unlocked: boolean; unlock_ticket: string; expires_at_epoch_secs: number }> {
		const res = await fetch(
			`${api.getBaseUrl()}/api/v1/public/shares/${encodeURIComponent(token)}/unlock`,
			{
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ password })
			}
		);
		const body = await res.json().catch(() => ({}));
		if (!res.ok) {
			const msg = body?.error?.message || `HTTP ${res.status}`;
			const err: any = new Error(msg);
			err.status = res.status;
			err.code = body?.error?.code;
			err.retryAfter = res.headers.get('Retry-After');
			throw err;
		}
		return body;
	},

	getPublicDownloadUrl(
		token: string,
		options: { unlockTicket?: string | null; path?: string; inline?: boolean } = {}
	): string {
		const params = new URLSearchParams();
		if (options.unlockTicket) params.set('unlock', options.unlockTicket);
		if (options.path) params.set('path', options.path);
		if (options.inline) params.set('inline', 'true');
		const qs = params.toString();
		return `${api.getBaseUrl()}/api/v1/public/shares/${encodeURIComponent(token)}/download${qs ? `?${qs}` : ''}`;
	}
};
