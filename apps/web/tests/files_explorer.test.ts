import { describe, it, expect, vi, beforeEach } from 'vitest';
import { files } from '../src/lib/stores/files.svelte';
import { filesApi } from '../src/lib/api/files';
import { sharesApi } from '../src/lib/api/shares';
import { api } from '../src/lib/api/client';
import { classifyPreviewKind, parseMarkdownBlocks } from '../src/lib/utils/filePreview';
import type {
	BrowseDirectoryResponse,
	FileItemView,
	FileMetadataResponse,
	FileVersionRecord,
	UploadCommitResponse,
	UploadInitResponse
} from '../src/lib/types/files';

describe('FilesApi HTTP client contracts', () => {
	beforeEach(() => {
		api.setTokens({ accessToken: 'mock_token', refreshToken: 'mock_refresh' });
	});

	it('calls GET /api/v1/files/browse with query parameters', async () => {
		const mockResponse: BrowseDirectoryResponse = {
			root_id: 'root-1',
			current_path: '/Movies',
			parent_path: '/',
			entries: [
				{
					name: 'Action',
					path: '/Movies/Action',
					file_type: 'directory',
					size_bytes: 0,
					modified_epoch_secs: 1700000000,
					mime_type: null,
					is_readonly: false
				},
				{
					name: 'Inception.mp4',
					path: '/Movies/Inception.mp4',
					file_type: 'file',
					size_bytes: 2500000000,
					modified_epoch_secs: 1700000100,
					mime_type: 'video/mp4',
					is_readonly: false
				}
			],
			total_count: 2
		};

		const fetchMock = vi.fn().mockResolvedValue({
			ok: true,
			status: 200,
			json: async () => mockResponse
		});
		vi.stubGlobal('fetch', fetchMock);

		const result = await filesApi.browseDirectory('root-1', '/Movies');
		expect(fetchMock).toHaveBeenCalledTimes(1);
		const [url] = fetchMock.mock.calls[0];
		expect(url).toContain('/api/v1/files/browse');
		expect(url).toContain('root_id=root-1');
		expect(url).toContain('path=%2FMovies');
		expect(result).toEqual(mockResponse);
	});

	it('constructs authorized download URL correctly', () => {
		const url = filesApi.getDownloadUrl('root-1', '/Movies/Inception.mp4');
		expect(url).toBe('/api/v1/files/download?root_id=root-1&path=%2FMovies%2FInception.mp4');
	});

	it('calls GET /api/v1/files/metadata and retrieves BLAKE3 checksum', async () => {
		const mockMeta: FileMetadataResponse = {
			root_id: 'root-1',
			path: '/Docs/Report.pdf',
			name: 'Report.pdf',
			file_type: 'file',
			size_bytes: 1048576,
			modified_epoch_secs: 1700000000,
			blake3_hex: 'af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262',
			mime_type: 'application/pdf',
			is_readonly: false
		};

		const fetchMock = vi.fn().mockResolvedValue({
			ok: true,
			status: 200,
			json: async () => mockMeta
		});
		vi.stubGlobal('fetch', fetchMock);

		const result = await filesApi.getFileMetadata('root-1', '/Docs/Report.pdf');
		expect(fetchMock).toHaveBeenCalledTimes(1);
		expect(result.blake3_hex).toBe(
			'af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262'
		);
	});

	it('handles chunked upload lifecycle (init, chunk, commit)', async () => {
		const initRes: UploadInitResponse = {
			upload_id: 'upl_123',
			root_id: 'root-1',
			path: '/Uploads/video.mp4',
			chunk_size_bytes: 4194304,
			total_size_bytes: 8388608
		};

		const commitRes: UploadCommitResponse = {
			path: '/Uploads/video.mp4',
			size_bytes: 8388608,
			blake3_hex: 'blake3_hash_hex',
			modified_epoch_secs: 1700000500
		};

		const fetchMock = vi
			.fn()
			.mockResolvedValueOnce({
				ok: true,
				status: 201,
				json: async () => initRes
			})
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => ({ upload_id: 'upl_123', chunk_index: 0, bytes_written: 4194304, current_total_bytes: 4194304 })
			})
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => commitRes
			});
		vi.stubGlobal('fetch', fetchMock);

		// Init
		const init = await filesApi.initUpload({
			root_id: 'root-1',
			path: '/Uploads/video.mp4',
			total_size_bytes: 8388608
		});
		expect(init.upload_id).toBe('upl_123');

		// Chunk
		const chunk = await filesApi.uploadChunk('upl_123', 0, 0, new Uint8Array([1, 2, 3]));
		expect(chunk.chunk_index).toBe(0);

		// Commit
		const commit = await filesApi.commitUpload('upl_123');
		expect(commit.size_bytes).toBe(8388608);
	});

	it('calls directory mutation endpoints (mkdir, rename, delete)', async () => {
		const fetchMock = vi
			.fn()
			.mockResolvedValueOnce({
				ok: true,
				status: 201,
				json: async () => ({ status: 'created', path: '/NewFolder' })
			})
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => ({ status: 'renamed', from: '/Old', to: '/New' })
			})
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => ({ status: 'deleted', path: '/New' })
			});
		vi.stubGlobal('fetch', fetchMock);

		await filesApi.createDirectory({ root_id: 'root-1', path: '/NewFolder' });
		await filesApi.renameEntry({ root_id: 'root-1', from_path: '/Old', to_path: '/New' });
		await filesApi.deleteEntry({ root_id: 'root-1', path: '/New' });

		expect(fetchMock).toHaveBeenCalledTimes(3);
	});

	it('calls historical versioning endpoints (listVersions, restoreVersion)', async () => {
		const mockVersions: FileVersionRecord[] = [
			{
				target_vfs_path: '/Doc.txt',
				version_timestamp_ms: 1700000000000,
				archived_filename: 'Doc.1700000000000.vumh',
				size_bytes: 120,
				blake3_hash: 'hash_v1'
			}
		];

		const fetchMock = vi
			.fn()
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => mockVersions
			})
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => ({ status: 'restored', path: '/Doc.txt', size_bytes: 120, version_timestamp_ms: 1700000000000 })
			});
		vi.stubGlobal('fetch', fetchMock);

		const versions = await filesApi.listVersions('root-1', '/Doc.txt');
		expect(versions.length).toBe(1);

		const restored = await filesApi.restoreVersion({
			root_id: 'root-1',
			path: '/Doc.txt',
			version_timestamp_ms: 1700000000000
		});
		expect(restored.status).toBe('restored');
	});
});

describe('FilesStore (Svelte 5 Runes Reactive Store)', () => {
	beforeEach(() => {
		files.currentRootId = 'root-1';
		files.currentPath = '/';
		files.entries = [];
		files.searchFilter = '';
		files.sortBy = 'name';
		files.sortAscending = true;
		files.activeUploads = [];
	});

	it('computes breadcrumbs accurately for deep virtual paths', () => {
		files.currentPath = '/Media/Movies/SciFi';
		const b = files.breadcrumbs;
		expect(b).toEqual([
			{ name: 'Root', path: '/' },
			{ name: 'Media', path: '/Media' },
			{ name: 'Movies', path: '/Media/Movies' },
			{ name: 'SciFi', path: '/Media/Movies/SciFi' }
		]);
	});

	it('sorts directories before regular files, then respects column sorting', () => {
		files.entries = [
			{ name: 'b_file.mp4', path: '/b_file.mp4', file_type: 'file', size_bytes: 500, modified_epoch_secs: 100, is_readonly: false },
			{ name: 'z_folder', path: '/z_folder', file_type: 'directory', size_bytes: 0, modified_epoch_secs: 200, is_readonly: false },
			{ name: 'a_file.txt', path: '/a_file.txt', file_type: 'file', size_bytes: 100, modified_epoch_secs: 300, is_readonly: false },
			{ name: 'a_folder', path: '/a_folder', file_type: 'directory', size_bytes: 0, modified_epoch_secs: 400, is_readonly: false }
		];

		// By name ascending: folders first (a_folder, z_folder), then files (a_file.txt, b_file.mp4)
		expect(files.filteredEntries.map((e) => e.name)).toEqual([
			'a_folder',
			'z_folder',
			'a_file.txt',
			'b_file.mp4'
		]);

		// Change sort to size ascending
		files.setSort('size');
		expect(files.filteredEntries.map((e) => e.name)).toEqual([
			'z_folder',
			'a_folder',
			'a_file.txt',
			'b_file.mp4'
		]);
	});

	it('filters entries by search query', () => {
		files.entries = [
			{ name: 'Matrix.mkv', path: '/Matrix.mkv', file_type: 'file', size_bytes: 1000, modified_epoch_secs: 1, is_readonly: false },
			{ name: 'Inception.mp4', path: '/Inception.mp4', file_type: 'file', size_bytes: 2000, modified_epoch_secs: 2, is_readonly: false },
			{ name: 'Notes.txt', path: '/Notes.txt', file_type: 'file', size_bytes: 50, modified_epoch_secs: 3, is_readonly: false }
		];

		files.searchFilter = 'matrix';
		expect(files.filteredEntries.map((e) => e.name)).toEqual(['Matrix.mkv']);

		files.searchFilter = 'mp4';
		expect(files.filteredEntries.map((e) => e.name)).toEqual(['Inception.mp4']);
	});

	it('manages active upload progress and dismissal', () => {
		files.activeUploads = [
			{
				upload_id: 'upl_1',
				file_name: 'test.iso',
				total_bytes: 1000,
				uploaded_bytes: 500,
				percentage: 50,
				status: 'staging'
			}
		];

		expect(files.activeUploads.length).toBe(1);
		files.dismissUpload('upl_1');
		expect(files.activeUploads.length).toBe(0);
	});

	it('manages batch selection, batch delete, and batch download cleanly', async () => {
		files.entries = [
			{ name: 'clip1.mp4', path: '/clip1.mp4', file_type: 'file', size_bytes: 1000, modified_epoch_secs: 1, is_readonly: false },
			{ name: 'clip2.mp4', path: '/clip2.mp4', file_type: 'file', size_bytes: 2000, modified_epoch_secs: 2, is_readonly: false },
			{ name: 'extras', path: '/extras', file_type: 'directory', size_bytes: 0, modified_epoch_secs: 3, is_readonly: false }
		];

		files.toggleSelection('/clip1.mp4');
		files.toggleSelection('/clip2.mp4');
		expect(files.selectedEntries.length).toBe(2);
		expect(files.isAllSelected).toBe(false);

		files.toggleSelectAll();
		expect(files.isAllSelected).toBe(true);
		expect(files.selectedPaths.length).toBe(3);

		const delSpy = vi.spyOn(filesApi, 'deleteEntry').mockResolvedValue({ status: 'deleted', path: '' });
		const navSpy = vi.spyOn(files, 'refresh').mockResolvedValue();

		await files.deleteSelected();
		expect(delSpy).toHaveBeenCalledTimes(3);
		expect(navSpy).toHaveBeenCalledTimes(1);
		expect(files.selectedPaths.length).toBe(0);

		delSpy.mockRestore();
		navSpy.mockRestore();
	});

	it('constructs inline preview URLs and calls POST /api/v1/files/transfer for dual-pane moves/copies', async () => {
		const inlineUrl = filesApi.getDownloadUrl('root-1', '/Docs/Spec.pdf', true);
		expect(inlineUrl).toBe('/api/v1/files/download?root_id=root-1&path=%2FDocs%2FSpec.pdf&inline=true');

		const fetchMock = vi.fn().mockResolvedValue({
			ok: true,
			status: 200,
			json: async () => ({
				status: 'moved',
				mode: 'move',
				source_root_id: 'root-1',
				from: '/Docs/Spec.pdf',
				dest_root_id: 'root-2',
				to: '/Archive/Spec.pdf',
				files_transferred: 1,
				bytes_transferred: 2048
			})
		});
		vi.stubGlobal('fetch', fetchMock);

		const res = await filesApi.transferFile({
			source_root_id: 'root-1',
			source_path: '/Docs/Spec.pdf',
			dest_root_id: 'root-2',
			dest_path: '/Archive/Spec.pdf',
			mode: 'move'
		});
		expect(res.status).toBe('moved');
		expect(fetchMock.mock.calls[0][0]).toBe('/api/v1/files/transfer');

		expect(classifyPreviewKind('spec.pdf', 'application/pdf')).toBe('pdf');
		expect(classifyPreviewKind('README.md', 'text/markdown')).toBe('markdown');
		expect(classifyPreviewKind('main.rs', null)).toBe('code');
		expect(classifyPreviewKind('photo.webp', 'image/webp')).toBe('image');

		const mdBlocks = parseMarkdownBlocks('# Heading\n- First item\n- Second item\n\nParagraph text');
		expect(mdBlocks.map((b) => b.type)).toEqual(['h1', 'list', 'paragraph']);

		files.toggleDualPane(true);
		expect(files.dualPaneEnabled).toBe(true);
		files.toggleDualPane(false);
		expect(files.dualPaneEnabled).toBe(false);
	});

	it('handles Share Links CRUD, public share unlock, and admin global toggle contracts', async () => {
		const createdShare = {
			share_id: 'shr_01',
			token: 'umhs_abc',
			share_url: '/s/umhs_abc',
			root_id: 'root-1',
			vfs_path: '/Docs/Spec.pdf',
			entry_kind: 'file',
			target_name: 'Spec.pdf',
			label: 'Review',
			created_by_account_id: 'acc_1',
			has_password: true,
			max_downloads: 5,
			download_count: 0,
			remaining_downloads: 5,
			created_at_epoch_secs: 1700000000,
			expires_at_epoch_secs: 1700086400,
			revoked_at_epoch_secs: null,
			status: 'active'
		};

		const fetchMock = vi
			.fn()
			.mockResolvedValueOnce({
				ok: true,
				status: 201,
				json: async () => createdShare
			})
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => [createdShare]
			})
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => ({ unlocked: true, unlock_ticket: 'ticket_xyz', expires_at_epoch_secs: 1700000900 })
			})
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => ({ revoked: true, share: { ...createdShare, status: 'revoked' } })
			})
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => ({ public_shares_enabled: false })
			});
		vi.stubGlobal('fetch', fetchMock);

		const created = await sharesApi.createShare({
			root_id: 'root-1',
			path: '/Docs/Spec.pdf',
			password: 'SecretPassword123',
			expires_in_hours: 24,
			max_downloads: 5
		});
		expect(created.share_url).toBe('/s/umhs_abc');
		expect(fetchMock.mock.calls[0][0]).toBe('/api/v1/shares');

		const list = await sharesApi.listShares({ rootId: 'root-1', path: '/Docs/Spec.pdf' });
		expect(list).toHaveLength(1);

		const unlocked = await sharesApi.unlockPublicShare('umhs_abc', 'SecretPassword123');
		expect(unlocked.unlock_ticket).toBe('ticket_xyz');

		const dlUrl = sharesApi.getPublicDownloadUrl('umhs_abc', { unlockTicket: 'ticket_xyz', inline: true });
		expect(dlUrl).toBe('/api/v1/public/shares/umhs_abc/download?unlock=ticket_xyz&inline=true');

		const revoked = await sharesApi.revokeShare('shr_01');
		expect(revoked.revoked).toBe(true);

		const toggled = await sharesApi.updateAdminShareSettings(false);
		expect(toggled.public_shares_enabled).toBe(false);
	});
});
