/**
 * Persistent Global Audio Player Store (Subphase 4.1.2)
 * Survives tab/route navigation across #media, #files, #storage, #platform, and #admin.
 */

import { filesApi } from '$lib/api/files';
import { api } from '$lib/api/client';
import { streamingApi } from '$lib/api/streaming';
import type { Track } from '$lib/types/media';
import type { StorageRootView } from '$lib/types/storage';

export type AudioStatus = 'idle' | 'loading' | 'playing' | 'paused' | 'error';
export type AudioRepeatMode = 'off' | 'all' | 'one';

export interface ResolvedTrackTarget {
	url: string;
	requiresAuthFetch: boolean;
}

function normalizeSlashPath(p: string): string {
	return p.replace(/\\/g, '/').replace(/\/+$/, '');
}

/**
 * Matches a catalog track's host path (`track.file_id`) against enrolled `storage.roots`
 * so audio streams cleanly through `/api/v1/files/download`, falling back to direct stream URL.
 */
export function resolveTrackSourceTarget(
	track: Track,
	roots: StorageRootView[]
): ResolvedTrackTarget {
	const rawFile = normalizeSlashPath(track.file_id || '');
	if (rawFile && roots.length > 0) {
		const isWinDrive = /^[a-zA-Z]:/.test(rawFile);
		const fileCmp = isWinDrive ? rawFile.toLowerCase() : rawFile;

		// Prefer the longest matching root prefix in case nested roots exist
		const sortedRoots = [...roots].sort(
			(a, b) =>
				normalizeSlashPath(b.canonical_host_path).length -
				normalizeSlashPath(a.canonical_host_path).length
		);

		for (const root of sortedRoots) {
			if (root.is_remote) continue;
			const rootNorm = normalizeSlashPath(root.canonical_host_path);
			if (!rootNorm) continue;
			const rootCmp = isWinDrive ? rootNorm.toLowerCase() : rootNorm;
			if (fileCmp === rootCmp || fileCmp.startsWith(`${rootCmp}/`)) {
				const relRaw = rawFile.slice(rootNorm.length).replace(/^\/+/, '');
				const relPath = `/${relRaw}`;
				const path = filesApi.getDownloadUrl(root.root_id, relPath, true);
				return {
					url: `${api.getBaseUrl()}${path}`,
					requiresAuthFetch: true
				};
			}
		}
	}

	return {
		url: streamingApi.getDirectStreamUrl(track.id, 'default'),
		requiresAuthFetch: true
	};
}

export class AudioPlayerStore {
	currentTrack = $state<Track | null>(null);
	queue = $state<Track[]>([]);
	queueIndex = $state<number>(-1);
	status = $state<AudioStatus>('idle');
	currentTime = $state<number>(0);
	duration = $state<number>(0);
	volume = $state<number>(0.9);
	isMuted = $state<boolean>(false);
	repeatMode = $state<AudioRepeatMode>('off');
	errorMessage = $state<string | null>(null);
	seekNonce = $state<number>(0);
	seekTargetSecs = $state<number>(0);

	isActive = $derived(this.currentTrack !== null);

	hasNext = $derived.by(() => {
		if (this.queue.length === 0) return false;
		if (this.repeatMode === 'all' || this.repeatMode === 'one') return true;
		return this.queueIndex >= 0 && this.queueIndex + 1 < this.queue.length;
	});

	hasPrevious = $derived.by(() => {
		if (this.queue.length === 0) return false;
		if (this.currentTime > 3) return true;
		if (this.repeatMode === 'all') return true;
		return this.queueIndex > 0;
	});

	progressPercent = $derived.by(() => {
		const dur = this.duration > 0 ? this.duration : (this.currentTrack?.duration_secs ?? 0);
		if (dur <= 0) return 0;
		return Math.min(100, Math.max(0, (this.currentTime / dur) * 100));
	});

	playTrack(track: Track, queueList?: Track[]): void {
		const nextQueue = queueList && queueList.length > 0 ? [...queueList] : [track];
		const idx = nextQueue.findIndex((t) => t.id === track.id);
		this.queue = idx >= 0 ? nextQueue : [track, ...nextQueue];
		this.queueIndex = idx >= 0 ? idx : 0;
		this.currentTrack = track;
		this.currentTime = 0;
		this.duration = track.duration_secs > 0 ? track.duration_secs : 0;
		this.errorMessage = null;
		this.status = 'loading';
	}

	togglePlayPause(): void {
		if (!this.currentTrack) return;
		if (this.status === 'playing' || this.status === 'loading') {
			this.status = 'paused';
		} else if (this.status === 'paused' || this.status === 'error') {
			this.errorMessage = null;
			this.status = 'playing';
		}
	}

	pause(): void {
		if (this.status === 'playing') {
			this.status = 'paused';
		}
	}

	seekTo(secs: number): void {
		const clamped = Math.max(0, secs);
		this.currentTime = clamped;
		this.seekTargetSecs = clamped;
		this.seekNonce += 1;
	}

	playNext(): boolean {
		if (this.queue.length === 0) return false;
		if (this.repeatMode === 'one' && this.currentTrack) {
			this.seekTo(0);
			this.status = 'playing';
			return true;
		}
		let nextIdx = this.queueIndex + 1;
		if (nextIdx >= this.queue.length) {
			if (this.repeatMode === 'all') {
				nextIdx = 0;
			} else {
				this.status = 'paused';
				return false;
			}
		}
		const nextTrack = this.queue[nextIdx];
		if (!nextTrack) return false;
		this.queueIndex = nextIdx;
		this.currentTrack = nextTrack;
		this.currentTime = 0;
		this.duration = nextTrack.duration_secs > 0 ? nextTrack.duration_secs : 0;
		this.errorMessage = null;
		this.status = 'loading';
		return true;
	}

	playPrevious(): boolean {
		if (!this.currentTrack) return false;
		if (this.currentTime > 3) {
			this.seekTo(0);
			return true;
		}
		if (this.queue.length === 0) return false;
		let prevIdx = this.queueIndex - 1;
		if (prevIdx < 0) {
			if (this.repeatMode === 'all') {
				prevIdx = this.queue.length - 1;
			} else {
				this.seekTo(0);
				return true;
			}
		}
		const prevTrack = this.queue[prevIdx];
		if (!prevTrack) return false;
		this.queueIndex = prevIdx;
		this.currentTrack = prevTrack;
		this.currentTime = 0;
		this.duration = prevTrack.duration_secs > 0 ? prevTrack.duration_secs : 0;
		this.errorMessage = null;
		this.status = 'loading';
		return true;
	}

	setVolume(nextVolume: number): void {
		this.volume = Math.min(1, Math.max(0, nextVolume));
		if (this.volume > 0 && this.isMuted) {
			this.isMuted = false;
		}
	}

	toggleMute(): void {
		this.isMuted = !this.isMuted;
	}

	cycleRepeatMode(): void {
		if (this.repeatMode === 'off') {
			this.repeatMode = 'all';
		} else if (this.repeatMode === 'all') {
			this.repeatMode = 'one';
		} else {
			this.repeatMode = 'off';
		}
	}

	stop(): void {
		this.currentTrack = null;
		this.queue = [];
		this.queueIndex = -1;
		this.status = 'idle';
		this.currentTime = 0;
		this.duration = 0;
		this.errorMessage = null;
	}
}

export const audioStore = new AudioPlayerStore();
