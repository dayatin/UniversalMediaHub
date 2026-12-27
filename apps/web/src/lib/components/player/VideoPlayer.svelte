<script lang="ts">
	import { onMount, onDestroy } from 'svelte';
	import Hls from 'hls.js';
	import { playerStore, VIDEO_PICTURE_PRESETS } from '../../stores/player.svelte';
	import { streamingApi } from '../../api/streaming';
	import { api } from '../../api/client';
	import { toast } from '../../stores/toast.svelte';
	import { mediaStore } from '../../stores/media.svelte';
	import { castStore } from '../../stores/casting.svelte';
	import { formatCastTime } from '../../types/casting';
	import { mediaApi } from '../../api/media';
	import { warmBrowserMediaProbe } from './webCodecsProbe';
	import { focusTrap } from '../../actions/focusTrap';
	import Button from '../Button.svelte';

	let videoElement = $state<HTMLVideoElement | null>(null);
	let containerElement = $state<HTMLDivElement | null>(null);
	let hlsInstance: Hls | null = null;
	let isScrubbing = $state<boolean>(false);
	let isHoveringScrubber = $state<boolean>(false);
	let scrubTime = $state<number>(0);
	let hoverTime = $state<number>(0);
	let trickplayFailed = $state<boolean>(false);
	let bufferedSecs = $state<number>(0);
	let isSettingsOpen = $state<boolean>(false);
	let isSubtitlesOpen = $state<boolean>(false);
	let isAudioOpen = $state<boolean>(false);
	let isQueueOpen = $state<boolean>(false);
	let isShortcutsOpen = $state<boolean>(false);
	let isPictureOpen = $state<boolean>(false);
	let isInfoOpen = $state<boolean>(false);
	let isControlsLocked = $state<boolean>(false);
	let lastSwitchedFromTitle = $state<string>('');
	let undoBannerTimer: ReturnType<typeof setTimeout> | null = null;
	let suppressPauseSync = false;
	let lastErrorRecoveryAt = 0;
	let prefetchAbortController: AbortController | null = null;
	const prefetchedSegmentUrls = new Set<string>();

	const baseCueTimes = new WeakMap<TextTrackCue, { start: number; end: number }>();
	const trackedTextTracks = new WeakSet<TextTrack>();

	let previewTime = $derived(isScrubbing ? scrubTime : hoverTime);
	let trickplayBucket = $derived(Math.floor(Math.max(0, previewTime) / 5) * 5);
	let trickplaySrc = $derived(
		playerStore.mediaId && (isScrubbing || isHoveringScrubber) && playerStore.duration > 0
			? streamingApi.getTrickplayUrl(playerStore.mediaId, trickplayBucket, 5)
			: ''
	);
	let canUsePip = $derived(
		typeof document !== 'undefined' &&
			Boolean((document as Document & { pictureInPictureEnabled?: boolean }).pictureInPictureEnabled)
	);
	let cueFontSizeCss = $derived(
		playerStore.subtitleStyle.fontSize === 'small'
			? '0.9375rem'
			: playerStore.subtitleStyle.fontSize === 'large'
				? '1.375rem'
				: playerStore.subtitleStyle.fontSize === 'xlarge'
					? '1.65rem'
					: '1.125rem'
	);
	let cueBgCss = $derived(`rgba(0, 0, 0, ${playerStore.subtitleStyle.bgOpacity})`);
	let cueShadowCss = $derived(
		playerStore.subtitleStyle.edgeStyle === 'outline'
			? '-1px -1px 0 #000, 1px -1px 0 #000, -1px 1px 0 #000, 1px 1px 0 #000, 0 2px 4px rgba(0, 0, 0, 0.9)'
			: playerStore.subtitleStyle.edgeStyle === 'none'
				? 'none'
				: '0 2px 6px rgba(0, 0, 0, 0.96)'
	);

	interface CollectionQueueItem {
		mediaId: string;
		versionId?: string;
		title: string;
		subtitle: string;
		durationSecs: number;
	}

	let collectionQueue = $derived.by<CollectionQueueItem[]>(() => {
		if (playerStore.activeQueueItems.length > 0) {
			return playerStore.activeQueueItems;
		}
		const items: CollectionQueueItem[] = [];
		for (const s of mediaStore.series) {
			for (const season of [...(s.seasons ?? [])].sort((a, b) => a.season_number - b.season_number)) {
				for (const ep of [...(season.episodes ?? [])].sort((a, b) => a.episode_number - b.episode_number)) {
					items.push({
						mediaId: ep.id,
						versionId: ep.versions[0]?.version_id,
						title: `${s.title} — ${ep.title}`,
						subtitle: `Season ${ep.season_number} • Episode ${ep.episode_number}`,
						durationSecs: ep.duration_secs
					});
				}
			}
		}
		for (const m of mediaStore.movies) {
			items.push({
				mediaId: m.id,
				versionId: m.versions[0]?.version_id,
				title: m.title,
				subtitle: m.release_year ? `${m.release_year} • Movie` : 'Movie',
				durationSecs: m.duration_secs
			});
		}
		return items;
	});

	let nextQueueItem = $derived.by<CollectionQueueItem | null>(() => {
		if (!playerStore.mediaId || collectionQueue.length === 0) return null;
		const idx = collectionQueue.findIndex((i) => i.mediaId === playerStore.mediaId);
		if (idx >= 0 && idx + 1 < collectionQueue.length) {
			return collectionQueue[idx + 1];
		}
		return null;
	});

	let prevQueueItem = $derived.by<CollectionQueueItem | null>(() => {
		if (!playerStore.mediaId || collectionQueue.length === 0) return null;
		const idx = collectionQueue.findIndex((i) => i.mediaId === playerStore.mediaId);
		if (idx > 0) {
			return collectionQueue[idx - 1];
		}
		return null;
	});

	let currentMediaDetails = $derived.by(() => {
		if (!playerStore.mediaId) return null;
		const m = mediaStore.movies.find((x) => x.id === playerStore.mediaId);
		if (m) {
			const v = m.versions.find((ver) => ver.version_id === playerStore.versionId) ?? m.versions[0];
			const fp = v?.file_id || m.file_id || '';
			const fileName = fp.split(/[\\/]/).pop() || fp;
			return { title: m.title, version: v, fileName, filePath: fp, year: m.release_year };
		}
		for (const s of mediaStore.series) {
			for (const se of s.seasons ?? []) {
				const ep = (se.episodes ?? []).find((e) => e.id === playerStore.mediaId);
				if (ep) {
					const v = ep.versions.find((ver) => ver.version_id === playerStore.versionId) ?? ep.versions[0];
					const fp = v?.file_id || '';
					const fileName = fp.split(/[\\/]/).pop() || fp;
					return { title: `${s.title} S${se.season_number}E${ep.episode_number}`, version: v, fileName, filePath: fp, year: null };
				}
			}
		}
		return null;
	});

	let initializedSessionId: string | null = null;

	function handlePageUnload() {
		const sid = playerStore.activeSession?.id;
		if (!sid) return;
		const token = api.getAccessToken();
		const url = `${api.getBaseUrl()}/api/v1/streaming/sessions/${encodeURIComponent(sid)}`;
		try {
			void fetch(url, {
				method: 'DELETE',
				headers: token ? { Authorization: `Bearer ${token}` } : {},
				keepalive: true
			});
		} catch {
			// Ignore unload cleanup errors
		}
	}

	onMount(() => {
		playerStore.initPreferences();
		void warmBrowserMediaProbe();
		window.addEventListener('keydown', handleKeydown);
		window.addEventListener('pagehide', handlePageUnload);
	});

	onDestroy(() => {
		window.removeEventListener('keydown', handleKeydown);
		window.removeEventListener('pagehide', handlePageUnload);
		cleanupPlayer();
	});

	$effect(() => {
		const sessionId = playerStore.activeSession?.id ?? null;
		const el = videoElement;
		if (sessionId && el) {
			if (initializedSessionId !== sessionId) {
				initializedSessionId = sessionId;
				suppressPauseSync = true;
				cleanupPlayer();
				setupPlayer();
			}
		} else if (!sessionId && initializedSessionId !== null) {
			initializedSessionId = null;
			cleanupPlayer();
		}
	});

	$effect(() => {
		if (castStore.isCastingMedia(playerStore.mediaId) && videoElement && !videoElement.paused) {
			videoElement.pause();
			playerStore.status = 'paused';
		}
	});

	$effect(() => {
		const el = videoElement;
		if (!el) return;
		const onEnterPip = () => {
			playerStore.isPipActive = true;
		};
		const onLeavePip = () => {
			playerStore.isPipActive = false;
		};
		el.addEventListener('enterpictureinpicture', onEnterPip);
		el.addEventListener('leavepictureinpicture', onLeavePip);
		return () => {
			el.removeEventListener('enterpictureinpicture', onEnterPip);
			el.removeEventListener('leavepictureinpicture', onLeavePip);
		};
	});

	$effect(() => {
		void trickplayBucket;
		void playerStore.mediaId;
		trickplayFailed = false;
	});

	function applySubtitleTimingOffset() {
		const el = videoElement;
		if (!el || !el.textTracks) return;
		const offsetSecs = playerStore.subtitleStyle.offsetMs / 1000;
		for (let i = 0; i < el.textTracks.length; i++) {
			const track = el.textTracks[i];
			if (!trackedTextTracks.has(track)) {
				trackedTextTracks.add(track);
				track.addEventListener?.('cuechange', () => {
					applySubtitleTimingOffset();
				});
			}
			const cues = track.cues;
			if (!cues) continue;
			for (let j = 0; j < cues.length; j++) {
				const cue = cues[j];
				let base = baseCueTimes.get(cue);
				if (!base) {
					base = { start: cue.startTime, end: cue.endTime };
					baseCueTimes.set(cue, base);
				}
				const shiftedStart = Math.max(0, base.start + offsetSecs);
				const shiftedEnd = Math.max(shiftedStart + 0.05, base.end + offsetSecs);
				if (Math.abs(cue.startTime - shiftedStart) > 0.001) {
					cue.startTime = shiftedStart;
				}
				if (Math.abs(cue.endTime - shiftedEnd) > 0.001) {
					cue.endTime = shiftedEnd;
				}
			}
		}
	}

	$effect(() => {
		const el = videoElement;
		const subId = playerStore.selectedSubtitleTrackId;
		void playerStore.subtitleStyle.offsetMs;
		if (!el || !el.textTracks) return;
		for (let i = 0; i < el.textTracks.length; i++) {
			el.textTracks[i].mode = subId >= 0 ? 'showing' : 'disabled';
		}
		applySubtitleTimingOffset();
	});

	function selectSubtitle(id: number) {
		playerStore.setSubtitleTrack(id);
		isSubtitlesOpen = false;
		playerStore.resetControlsTimeout();
		void playerStore.sendHeartbeat();
	}

	async function selectAudio(id: number) {
		isAudioOpen = false;
		playerStore.resetControlsTimeout();
		await playerStore.switchAudioTrack(id);
	}

	function setupPlayer() {
		if (!videoElement || !playerStore.activeSession) return;

		const session = playerStore.activeSession;
		const masterUrl = streamingApi.getMasterPlaylistUrl(session.id);
		playerStore.prefetchedSegments = 0;
		prefetchAbortController?.abort();
		prefetchAbortController = typeof AbortController !== 'undefined' ? new AbortController() : null;
		prefetchedSegmentUrls.clear();
		void playerStore.loadCapabilities();

		if (session.category === 'DirectPlay') {
			// Direct Progressive streaming with resume offset
			const directUrl = streamingApi.getDirectStreamUrl(session.media_id, session.version_id);
			const relStart = Math.max(0, playerStore.currentTime);
			videoElement.src = directUrl;
			videoElement.addEventListener(
				'loadedmetadata',
				() => {
					if (videoElement) {
						videoElement.playbackRate = playerStore.playbackRate;
						if (relStart > 0.5 && relStart < (videoElement.duration || Infinity)) {
							videoElement.currentTime = relStart;
						}
					}
					suppressPauseSync = false;
				},
				{ once: true }
			);
			videoElement.load();
			void videoElement.play().catch(() => { playerStore.status = 'paused'; });
		} else if (Hls.isSupported()) {
			const estimatedBps = playerStore.estimateInitialNetworkBps();
			const bufCfg = playerStore.getAdaptiveBufferConfig();

			hlsInstance = new Hls({
				enableWorker: true,
				lowLatencyMode: false,
				backBufferLength: bufCfg.backBufferLength,
				maxBufferLength: bufCfg.maxBufferLength,
				maxMaxBufferLength: bufCfg.maxMaxBufferLength,
				highBufferWatchdogPeriod: 2,
				nudgeMaxRetry: 5,
				startLevel: -1,
				abrEwmaDefaultEstimate: estimatedBps,
				abrEwmaFastLive: 3.0,
				abrEwmaSlowLive: 9.0,
				abrEwmaFastVoD: 3.0,
				abrEwmaSlowVoD: 9.0,
				abrBandWidthFactor: 0.85,
				abrBandWidthUpFactor: 0.65,
				manifestLoadingTimeOut: 15000,
				levelLoadingTimeOut: 15000,
				fragLoadingTimeOut: 20000
			});

			hlsInstance.loadSource(masterUrl);
			hlsInstance.attachMedia(videoElement);

			hlsInstance.on(Hls.Events.MANIFEST_PARSED, (_, data) => {
				playerStore.qualityLevels = data.levels.map((lvl, idx) => ({
					index: idx,
					label: lvl.bitrate
						? `${lvl.height}p (${(lvl.bitrate / 1_000_000).toFixed(1)} Mbps)`
						: `${lvl.height}p`,
					bitrate: lvl.bitrate,
					width: lvl.width,
					height: lvl.height
				}));

				const relStart = Math.max(0, playerStore.currentTime - (playerStore.streamOffsetSecs || 0));
				if (videoElement) {
					videoElement.playbackRate = playerStore.playbackRate;
					if (relStart > 0.5) {
						videoElement.currentTime = relStart;
					}
				}

				suppressPauseSync = false;
				void videoElement!.play().catch(() => { playerStore.status = 'paused'; });
			});

			hlsInstance.on(Hls.Events.LEVEL_SWITCHED, (_, data) => {
				const lvl = hlsInstance?.levels[data.level];
				if (lvl) {
					playerStore.activeQualityLabel = `${lvl.height}p`;
					playerStore.networkEstimateKbps = Math.round(
						(hlsInstance?.bandwidthEstimate || lvl.bitrate || 0) / 1000
					);
				}
			});

			hlsInstance.on(Hls.Events.FRAG_LOADED, (_, data) => {
				const bw = hlsInstance?.bandwidthEstimate;
				if (bw && Number.isFinite(bw)) {
					playerStore.networkEstimateKbps = Math.round(bw / 1000);
				}
				const loading = data.frag?.stats?.loading;
				if (loading && loading.first - loading.start > 800 && hlsInstance && hlsInstance.loadLevel > 0) {
					// High latency detected: cap upward jump conservatively on slow WAN links
					const lower = Math.max(0, hlsInstance.loadLevel - 1);
					hlsInstance.nextLoadLevel = lower;
				}
				const conn =
					typeof navigator !== 'undefined'
						? (navigator as unknown as { connection?: { saveData?: boolean } }).connection
						: undefined;
				const lvlIdx = typeof data.frag?.level === 'number' ? data.frag.level : -1;
				const levelDetails = lvlIdx >= 0 ? hlsInstance?.levels?.[lvlIdx]?.details : undefined;
				const targetSn = typeof data.frag?.sn === 'number' ? data.frag.sn + 2 : -1;
				const aheadFrag = levelDetails?.fragments?.find((f) => f.sn === targetSn);
				if (
					!conn?.saveData &&
					aheadFrag?.url &&
					playerStore.bufferAheadSecs < bufCfg.maxBufferLength &&
					!prefetchedSegmentUrls.has(aheadFrag.url)
				) {
					if (prefetchedSegmentUrls.size > 64) prefetchedSegmentUrls.clear();
					prefetchedSegmentUrls.add(aheadFrag.url);
					void fetch(aheadFrag.url, {
						signal: prefetchAbortController?.signal,
						credentials: 'same-origin'
					})
						.then((res) => {
							if (res.ok) playerStore.prefetchedSegments += 1;
						})
						.catch(() => {});
				}
			});

			hlsInstance.on(Hls.Events.ERROR, (_, data) => {
				if (!hlsInstance) return;
				const stepDownOrLowest = (): boolean => {
					if (!hlsInstance || !hlsInstance.levels.length) return false;
					const cur = hlsInstance.loadLevel >= 0 ? hlsInstance.loadLevel : hlsInstance.currentLevel;
					if (cur > 0) {
						const lower = Math.max(0, cur - 1);
						hlsInstance.nextLoadLevel = lower;
						hlsInstance.currentLevel = lower;
						playerStore.selectedQualityIndex = -1;
						playerStore.abrDowngradeCount += 1;
						const label = hlsInstance.levels[lower]?.height ? `${hlsInstance.levels[lower].height}p` : 'lowest profile';
						toast.info('Adaptive Downgrade', `Stepping down to ${label} to preserve smooth playback`);
						return true;
					}
					return false;
				};

				if (
					data.details === Hls.ErrorDetails.BUFFER_STALLED_ERROR ||
					data.details === Hls.ErrorDetails.FRAG_LOAD_TIMEOUT
				) {
					stepDownOrLowest();
				}

				if (data.fatal) {
					const now = Date.now();
					switch (data.type) {
						case Hls.ErrorTypes.NETWORK_ERROR:
							stepDownOrLowest();
							if (now - lastErrorRecoveryAt > 1500) {
								lastErrorRecoveryAt = now;
								hlsInstance.startLoad();
							}
							break;
						case Hls.ErrorTypes.MEDIA_ERROR:
							if (now - lastErrorRecoveryAt > 1500) {
								lastErrorRecoveryAt = now;
								hlsInstance.recoverMediaError();
							}
							break;
						default:
							if (!stepDownOrLowest()) {
								playerStore.status = 'error';
								playerStore.errorMessage = `HLS Fatal Error: ${data.details}`;
								cleanupPlayer();
							} else {
								hlsInstance.startLoad();
							}
							break;
					}
				}
			});
		} else if (videoElement.canPlayType('application/vnd.apple.mpegurl')) {
			// Native HLS (Safari/iOS)
			videoElement.src = masterUrl;
			videoElement.load();
			void videoElement.play().catch(() => { playerStore.status = 'paused'; });
		} else {
			playerStore.status = 'error';
			playerStore.errorMessage = 'HLS streaming is not supported on this browser platform.';
		}
	}

	function cleanupPlayer() {
		prefetchAbortController?.abort();
		prefetchAbortController = null;
		prefetchedSegmentUrls.clear();
		if (hlsInstance) {
			hlsInstance.destroy();
			hlsInstance = null;
		}
		if (videoElement) {
			videoElement.removeAttribute('src');
			videoElement.load();
		}
	}

	function handleTimeUpdate() {
		if (!videoElement || isScrubbing) return;
		const ct = videoElement.currentTime;
		const baseOffset = playerStore.streamOffsetSecs || 0;
		if (Number.isFinite(ct) && ct >= 0) {
			playerStore.currentTime = baseOffset + ct;
		}
		if (videoElement.seekable && videoElement.seekable.length > 0) {
			bufferedSecs = baseOffset + videoElement.seekable.end(videoElement.seekable.length - 1);
		}
		if (videoElement.buffered && videoElement.buffered.length > 0 && Number.isFinite(ct)) {
			for (let i = 0; i < videoElement.buffered.length; i++) {
				if (ct >= videoElement.buffered.start(i) && ct <= videoElement.buffered.end(i)) {
					playerStore.bufferAheadSecs = Math.max(
						0,
						Math.round((videoElement.buffered.end(i) - ct) * 10) / 10
					);
					break;
				}
			}
		}
		const vd = videoElement.duration;
		if (Number.isFinite(vd) && vd > 0 && playerStore.duration <= 0) {
			playerStore.duration = Math.round(baseOffset + vd);
		}
	}

	function togglePlay() {
		if (!videoElement) return;
		if (videoElement.paused) {
			void videoElement.play();
			playerStore.status = 'playing';
		} else {
			videoElement.pause();
			playerStore.status = 'paused';
		}
		playerStore.resetControlsTimeout();
	}

	function seek(seconds: number) {
		if (!videoElement) return;
		const maxDur = playerStore.duration > 0 ? playerStore.duration : seconds;
		const target = Math.max(0, Math.min(seconds, maxDur));
		const baseOffset = playerStore.streamOffsetSecs || 0;

		if (playerStore.activeSession?.category === 'DirectPlay') {
			videoElement.currentTime = target;
			playerStore.currentTime = target;
			playerStore.resetControlsTimeout();
			return;
		}

		let maxSeekableAbs = baseOffset;
		if (videoElement.seekable && videoElement.seekable.length > 0) {
			maxSeekableAbs = baseOffset + videoElement.seekable.end(videoElement.seekable.length - 1);
		}

		// Instant client-side scrub whenever target sits inside current transcoded stream window;
		// otherwise transparently jump server FFmpeg worker via `-ss <target>`.
		if (target >= baseOffset && target <= maxSeekableAbs + 0.25) {
			videoElement.currentTime = Math.max(0, target - baseOffset);
			playerStore.currentTime = target;
		} else {
			void playerStore.seekTranscodeTo(target);
		}
		playerStore.resetControlsTimeout();
	}

	function seekRelative(deltaSecs: number) {
		seek(playerStore.currentTime + deltaSecs);
	}

	function handleVolumeChange(e: Event) {
		const target = e.target as HTMLInputElement;
		const vol = parseFloat(target.value);
		if (videoElement) {
			videoElement.volume = vol;
			videoElement.muted = vol === 0;
			playerStore.volume = vol;
			playerStore.isMuted = vol === 0;
		}
		playerStore.resetControlsTimeout();
	}

	function toggleMute() {
		if (!videoElement) return;
		videoElement.muted = !videoElement.muted;
		playerStore.isMuted = videoElement.muted;
		playerStore.resetControlsTimeout();
	}

	function changePlaybackRate(rate: number) {
		if (!videoElement) return;
		videoElement.playbackRate = rate;
		playerStore.setPlaybackRate(rate);
		isSettingsOpen = false;
		playerStore.resetControlsTimeout();
	}

	function changeQuality(index: number) {
		playerStore.setQuality(index);
		if (hlsInstance) {
			if (index === -1) {
				hlsInstance.autoLevelCapping = -1;
				hlsInstance.nextLoadLevel = -1;
			}
			hlsInstance.currentLevel = index;
		}
		isSettingsOpen = false;
		playerStore.resetControlsTimeout();
	}

	function toggleFullscreen() {
		if (!containerElement) return;
		if (!document.fullscreenElement) {
			void containerElement.requestFullscreen().then(() => {
				playerStore.isFullscreen = true;
			});
		} else {
			void document.exitFullscreen().then(() => {
				playerStore.isFullscreen = false;
			});
		}
		playerStore.resetControlsTimeout();
	}

	async function togglePip() {
		if (!videoElement || typeof document === 'undefined') return;
		try {
			if (document.pictureInPictureElement === videoElement) {
				await document.exitPictureInPicture();
				playerStore.isPipActive = false;
			} else if (typeof videoElement.requestPictureInPicture === 'function') {
				await videoElement.requestPictureInPicture();
				playerStore.isPipActive = true;
			}
		} catch {
			toast.info('Picture-in-Picture', 'PiP could not be activated on the current media frame.');
		}
		playerStore.resetControlsTimeout();
	}

	function updateScrubberHover(e: PointerEvent) {
		if (!(playerStore.duration > 0)) return;
		const el = e.currentTarget as HTMLElement | null;
		if (!el) return;
		const rect = el.getBoundingClientRect();
		if (rect.width <= 0) return;
		const ratio = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
		hoverTime = ratio * playerStore.duration;
	}

	function handleClose() {
		if (typeof document !== 'undefined' && document.pictureInPictureElement) {
			void document.exitPictureInPicture().catch(() => {});
		}
		playerStore.isPipActive = false;
		isShortcutsOpen = false;
		isQueueOpen = false;
		cleanupPlayer();
		void playerStore.stopAndClose();
	}

	function handleBackToLibrary() {
		handleClose();
		if (typeof window !== 'undefined') {
			window.location.hash = '#media';
		}
	}

	function playCollectionItem(item: CollectionQueueItem) {
		isQueueOpen = false;
		if (playerStore.title && playerStore.mediaId !== item.mediaId) {
			lastSwitchedFromTitle = playerStore.title;
			if (undoBannerTimer) clearTimeout(undoBannerTimer);
			undoBannerTimer = setTimeout(() => { lastSwitchedFromTitle = ''; }, 10000);
		}
		void playerStore.loadAndPlay(item.mediaId, item.versionId, item.title, item.subtitle);
	}

	function handleGoBackPrevious() {
		if (undoBannerTimer) clearTimeout(undoBannerTimer);
		lastSwitchedFromTitle = '';
		if (playerStore.playbackHistory.length > 0) {
			void playerStore.goBackToPreviousVideo();
		} else if (prevQueueItem) {
			void playerStore.loadAndPlay(prevQueueItem.mediaId, prevQueueItem.versionId, prevQueueItem.title, prevQueueItem.subtitle);
		}
	}

	function closeAllPopovers() {
		isSubtitlesOpen = false;
		isAudioOpen = false;
		isSettingsOpen = false;
		isPictureOpen = false;
		isInfoOpen = false;
		isQueueOpen = false;
	}

	let hasOpenPopover = $derived(
		isSubtitlesOpen || isAudioOpen || isSettingsOpen || isPictureOpen || isInfoOpen || isQueueOpen
	);

	function handleRootPointerDown(e: PointerEvent) {
		if (!hasOpenPopover) return;
		const target = e.target as Element | null;
		if (!target?.closest('[data-umh-popover]')) {
			closeAllPopovers();
			playerStore.resetControlsTimeout();
		}
	}

	function handleVideoClick() {
		if (hasOpenPopover) {
			closeAllPopovers();
			return;
		}
		togglePlay();
	}

	function handleKeydown(e: KeyboardEvent) {
		if (!playerStore.activeSession) return;

		if (isShortcutsOpen && e.key === 'Escape') {
			e.preventDefault();
			isShortcutsOpen = false;
			return;
		}

		// Keyboard controls
		if (e.key === ' ' || e.key === 'k') {
			e.preventDefault();
			togglePlay();
		} else if (e.key === 'ArrowLeft') {
			e.preventDefault();
			seekRelative(-10);
		} else if (e.key === 'ArrowRight') {
			e.preventDefault();
			seekRelative(10);
		} else if (e.key === 'ArrowUp') {
			e.preventDefault();
			if (videoElement) {
				const newVol = Math.min(1, videoElement.volume + 0.1);
				videoElement.volume = newVol;
				playerStore.volume = newVol;
			}
		} else if (e.key === 'ArrowDown') {
			e.preventDefault();
			if (videoElement) {
				const newVol = Math.max(0, videoElement.volume - 0.1);
				videoElement.volume = newVol;
				playerStore.volume = newVol;
			}
		} else if (e.key === 'm' || e.key === 'M') {
			e.preventDefault();
			toggleMute();
		} else if (e.key === 'f' || e.key === 'F') {
			e.preventDefault();
			toggleFullscreen();
		} else if (e.key === 'p' || e.key === 'P') {
			e.preventDefault();
			void togglePip();
		} else if (e.key === 's' || e.key === 'S') {
			e.preventDefault();
			playerStore.cycleSkin();
		} else if (e.key === '?') {
			e.preventDefault();
			isShortcutsOpen = !isShortcutsOpen;
		} else if (e.key === 'Escape') {
			e.preventDefault();
			if (hasOpenPopover) {
				closeAllPopovers();
			} else {
				handleClose();
			}
		}
	}
</script>

{#if playerStore.activeSession}
	<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
	<div
		id="umh-player-root"
		data-player-skin={playerStore.skin}
		bind:this={containerElement}
		style:--umh-cue-size={cueFontSizeCss}
		style:--umh-cue-color={playerStore.subtitleStyle.textColor}
		style:--umh-cue-bg={cueBgCss}
		style:--umh-cue-shadow={cueShadowCss}
		class="umh-video-theater fixed inset-0 z-50 bg-black flex items-center justify-center select-none overflow-hidden font-sans group {playerStore.skin === 'theater' ? 'p-2 sm:p-5' : ''}"
		role="region"
		aria-label="Media Player"
		onpointerdown={handleRootPointerDown}
		onmousemove={() => playerStore.resetControlsTimeout()}
	>
		<!-- Zero-copy compositor GPU sharpening & TV R/B Color-Channel Swap SVG filters -->
		<svg class="sr-only w-0 h-0" aria-hidden="true">
			<defs>
				<filter id="umh-cas-upscale" color-interpolation-filters="sRGB">
					<feConvolveMatrix
						order="3"
						kernelMatrix="0 -0.22 0 -0.22 1.88 -0.22 0 -0.22 0"
						preserveAlpha="true"
					/>
				</filter>
				<filter id="umh-swap-rb" color-interpolation-filters="sRGB">
					<feColorMatrix
						type="matrix"
						values="0 0 1 0 0  0 1 0 0 0  1 0 0 0 0  0 0 0 1 0"
					/>
				</filter>
			</defs>
		</svg>

		<!-- Native HTML5 Video Element -->
		<video
			bind:this={videoElement}
			class="w-full h-full cursor-pointer {playerStore.aspectMode === 'cover' ? 'object-cover' : playerStore.aspectMode === 'fill' ? 'object-fill' : 'object-contain'} {playerStore.skin === 'theater' ? 'rounded-xl ring-1 ring-white/15 shadow-2xl' : ''}"
			style:filter={playerStore.videoFilterCss}
			loop={playerStore.isLooping}
			playsinline
			ontimeupdate={handleTimeUpdate}
			onwaiting={() => { playerStore.status = 'buffering'; }}
			onplaying={() => { suppressPauseSync = false; playerStore.status = 'playing'; }}
			onpause={() => { if (!suppressPauseSync) playerStore.status = 'paused'; }}
			onended={() => {
				playerStore.status = 'ended';
				void playerStore.sendHeartbeat();
				if (playerStore.autoAdvanceQueue && playerStore.activeQueueId && nextQueueItem) {
					playCollectionItem(nextQueueItem);
				}
			}}
			onclick={handleVideoClick}
		>
			{#if playerStore.selectedSubtitleTrackId >= 0 && playerStore.mediaId}
				{#key playerStore.selectedSubtitleTrackId}
					<track
						kind="subtitles"
						srclang={playerStore.subtitleTracks.find((t) => t.id === playerStore.selectedSubtitleTrackId)?.language || 'en'}
						label={playerStore.subtitleTracks.find((t) => t.id === playerStore.selectedSubtitleTrackId)?.label || 'Subtitles'}
						src={streamingApi.getSubtitleUrl(playerStore.mediaId, playerStore.selectedSubtitleTrackId)}
						onload={applySubtitleTimingOffset}
						default
					/>
				{/key}
			{/if}
		</video>

		<!-- Buffering Spinner Overlay -->
		{#if playerStore.status === 'buffering' || playerStore.status === 'loading'}
			<div class="absolute inset-0 flex items-center justify-center pointer-events-none bg-black/20">
				<div class="w-16 h-16 rounded-full border-4 border-blue-500/20 border-t-blue-500 animate-spin"></div>
			</div>
		{/if}

		<!-- Error Banner Overlay -->
		{#if playerStore.status === 'error'}
			<div class="absolute inset-0 flex flex-col items-center justify-center bg-black/90 p-6 text-center space-y-4">
				<div class="w-16 h-16 rounded-2xl bg-rose-500/20 text-rose-400 flex items-center justify-center">
					<svg class="w-8 h-8" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
					</svg>
				</div>
				<h2 class="text-xl font-bold text-white">Playback Error</h2>
				<p class="text-sm text-slate-300 max-w-md">{playerStore.errorMessage}</p>
				<Button variant="secondary" onclick={handleClose}>
					Close Player
				</Button>
			</div>
		{/if}

		<!-- Remote Cast Session Theater Controller Overlay -->
		{#if castStore.isCastingMedia(playerStore.mediaId) && castStore.activeCastSession}
			{@const cs = castStore.activeCastSession}
			<div class="absolute inset-0 z-20 flex flex-col items-center justify-center bg-black/85 backdrop-blur-md p-6 text-center space-y-5 pointer-events-auto">
				<div class="w-16 h-16 rounded-2xl bg-indigo-500/20 border border-indigo-400/40 text-indigo-300 flex items-center justify-center">
					<svg class="w-8 h-8" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M2 16.1A5 5 0 015.9 20M2 12.05A9 9 0 019.95 20M2 8V6a2 2 0 012-2h16a2 2 0 012 2v12a2 2 0 01-2 2h-6" />
					</svg>
				</div>
				<div class="space-y-1 max-w-lg">
					<p class="text-xs uppercase tracking-widest text-indigo-300 font-semibold">
						Casting on {cs.target_name} ({cs.playback_state})
					</p>
					<h2 class="text-xl font-bold text-white">{cs.title}</h2>
					{#if cs.subtitle}
						<p class="text-xs text-slate-300">{cs.subtitle}</p>
					{/if}
					<p class="text-xs font-mono text-slate-400 pt-1">
						{formatCastTime(cs.position_secs)} / {formatCastTime(cs.duration_secs)} · {cs.transport_status}
					</p>
				</div>
				<div class="flex flex-wrap items-center justify-center gap-2">
					<button
						type="button"
						class="px-3 py-1.5 rounded-lg text-xs font-semibold bg-slate-800 hover:bg-slate-700 text-white border border-slate-600 transition-colors"
						onclick={() => void castStore.skipBy(-15)}
					>
						-15s
					</button>
					<Button size="sm" variant="primary" onclick={() => void castStore.togglePlayPause()}>
						{cs.playback_state === 'Playing' ? 'Pause TV' : 'Play TV'}
					</Button>
					<button
						type="button"
						class="px-3 py-1.5 rounded-lg text-xs font-semibold bg-slate-800 hover:bg-slate-700 text-white border border-slate-600 transition-colors"
						onclick={() => void castStore.skipBy(15)}
					>
						+15s
					</button>
					<button
						type="button"
						class="px-3 py-1.5 rounded-lg text-xs font-semibold bg-slate-800 hover:bg-slate-700 text-white border border-slate-600 transition-colors"
						onclick={async () => {
							const pos = cs.position_secs;
							await castStore.stopSession();
							seek(pos);
							if (videoElement && videoElement.paused) {
								void videoElement.play().catch(() => {});
								playerStore.status = 'playing';
							}
						}}
					>
						Resume Here
					</button>
					<Button size="sm" variant="danger" onclick={() => void castStore.stopSession()}>
						Stop Cast
					</Button>
				</div>
			</div>
		{/if}

		<!-- Controls Overlay Layer (auto-hides on inactivity) -->
		<div
			class="absolute inset-0 flex flex-col justify-between p-6 pointer-events-none transition-opacity duration-300 {playerStore.isControlsVisible ? 'opacity-100' : 'opacity-0'}"
		>
			<!-- Top Header Bar -->
			<div class="flex flex-wrap items-center justify-between gap-3 pointer-events-auto bg-gradient-to-b from-black/85 via-black/45 to-transparent p-4 -m-6 mb-0">
				<div class="flex items-center gap-3 min-w-0">
					<button
						type="button"
						onclick={handleBackToLibrary}
						class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white/15 hover:bg-white/25 text-white text-xs font-semibold border border-white/15 transition-colors shrink-0"
						aria-label="Back to Media Library"
					>
						<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M10 19l-7-7m0 0l7-7m-7 7h18" />
						</svg>
						<span>Library</span>
					</button>
					<div class="space-y-0.5 min-w-0">
						<h1 class="text-base sm:text-lg font-bold text-white drop-shadow-md truncate">
							{playerStore.title || 'Playing Media'}
						</h1>
						{#if playerStore.subtitle}
							<p class="text-xs text-blue-300 font-medium drop-shadow-md truncate">
								{playerStore.subtitle}
							</p>
						{/if}
					</div>
				</div>

				<div class="flex items-center gap-2 shrink-0">
					{#if playerStore.playbackHistory.length > 0}
						<button
							type="button"
							onclick={handleGoBackPrevious}
							class="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-amber-500/25 hover:bg-amber-500/40 text-amber-200 text-xs font-semibold border border-amber-400/40 transition-colors"
							title="Return to previous video"
						>
							<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 19l-7-7 7-7" />
							</svg>
							<span>Prev Video</span>
						</button>
					{/if}
					{#if collectionQueue.length > 1}
						<button
							type="button"
							data-umh-popover
							onclick={() => { const next = !isQueueOpen; closeAllPopovers(); isQueueOpen = next; }}
							class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-semibold border transition-colors {isQueueOpen ? 'bg-blue-600 text-white border-blue-400' : 'bg-white/15 hover:bg-white/25 text-white border-white/15'}"
							aria-label="Open collection playlist"
						>
							<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6h16M4 10h16M4 14h10M4 18h6" />
							</svg>
							<span>{playerStore.activeQueueName || 'Collection'} ({collectionQueue.length})</span>
						</button>
					{/if}
					<button
						type="button"
						data-umh-popover
						onclick={() => { const next = !isInfoOpen; closeAllPopovers(); isInfoOpen = next; }}
						class="w-9 h-9 rounded-full flex items-center justify-center border transition-colors {isInfoOpen ? 'bg-blue-600 text-white border-blue-400' : 'bg-white/10 hover:bg-white/20 text-white border-transparent'}"
						aria-label="Stream & File Info"
						title="Source File & Stream Info"
					>
						<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
						</svg>
					</button>
					<button
						type="button"
						onclick={() => { isControlsLocked = !isControlsLocked; }}
						class="w-9 h-9 rounded-full flex items-center justify-center border transition-colors {isControlsLocked ? 'bg-amber-600 text-white border-amber-400' : 'bg-white/10 hover:bg-white/20 text-white border-transparent'}"
						aria-label={isControlsLocked ? 'Unlock controls' : 'Lock controls'}
						title={isControlsLocked ? 'Unlock Player Controls' : 'Lock Controls (prevent accidental clicks)'}
					>
						<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d={isControlsLocked ? 'M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z' : 'M8 11V7a4 4 0 118 0m-4 8v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2z'} />
						</svg>
					</button>
					{#if playerStore.skin !== 'minimal'}
						<div class="hidden md:block px-2 py-0.5 rounded text-[11px] font-bold bg-blue-500/20 text-blue-400 border border-blue-500/30">
							{playerStore.activeSession?.category || 'HLS ABR'}
						</div>
						<div class="hidden sm:flex items-center gap-1.5 px-2 py-0.5 rounded text-[11px] font-medium bg-slate-800 border border-slate-700">
							<span>{playerStore.activeQualityLabel}</span>
							{#if playerStore.networkEstimateKbps > 0}
								<span>• {playerStore.networkEstimateKbps} kbps</span>
							{/if}
							{#if playerStore.bufferAheadSecs > 0}
								<span>• {playerStore.bufferAheadSecs}s buf</span>
							{/if}
							{#if playerStore.prefetchedSegments > 0}
								<span>• {playerStore.prefetchedSegments} prefetched</span>
							{/if}
						</div>
					{/if}
					<button
						type="button"
						class="w-9 h-9 rounded-full flex items-center justify-center bg-white/10 hover:bg-white/20 text-white text-xs font-bold transition-colors focus:outline-none focus:ring-2 focus:ring-white"
						onclick={() => { isShortcutsOpen = !isShortcutsOpen; }}
						aria-label="Keyboard shortcuts"
						title="Keyboard Shortcuts (?)"
					>
						?
					</button>
					<button
						type="button"
						class="w-9 h-9 rounded-full flex items-center justify-center bg-white/10 hover:bg-white/20 text-white transition-colors focus:outline-none focus:ring-2 focus:ring-white"
						onclick={handleClose}
						aria-label="Close video player"
					>
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
						</svg>
					</button>
				</div>
			</div>

			<!-- Undo Accidental Next / Switched Video Banner -->
			{#if lastSwitchedFromTitle && playerStore.playbackHistory.length > 0}
				<div class="pointer-events-auto self-center flex items-center gap-3 px-4 py-2 rounded-full bg-slate-900/95 border border-amber-400/50 shadow-2xl text-xs text-white">
					<span class="truncate max-w-[220px]">Switched from <strong>{lastSwitchedFromTitle}</strong></span>
					<button
						type="button"
						onclick={handleGoBackPrevious}
						class="px-2.5 py-1 rounded-full bg-amber-500 hover:bg-amber-400 text-slate-950 font-bold transition-colors"
					>
						Go Back
					</button>
					<button
						type="button"
						onclick={() => { lastSwitchedFromTitle = ''; }}
						class="text-slate-400 hover:text-white"
						aria-label="Dismiss"
					>
						x
					</button>
				</div>
			{/if}

			<!-- Stream & Source File Info Overlay -->
			{#if isInfoOpen}
				<div data-umh-popover class="pointer-events-auto self-end w-full sm:w-96 rounded-2xl bg-slate-950/95 border border-slate-700 p-4 shadow-2xl space-y-2 text-xs text-slate-200">
					<div class="flex items-center justify-between border-b border-slate-800 pb-2">
						<span class="font-bold text-white">Stream &amp; Source File Details</span>
						<button type="button" class="text-slate-400 hover:text-white" onclick={() => { isInfoOpen = false; }}>Close</button>
					</div>
					<div class="space-y-1 font-mono text-[11px]">
						<div><span class="text-slate-400">Mode:</span> {playerStore.activeSession?.category || 'HLS ABR'}</div>
						<div><span class="text-slate-400">Playing:</span> {playerStore.activeQualityLabel} ({playerStore.networkEstimateKbps} kbps est.)</div>
						<div><span class="text-slate-400">Buffer:</span> {playerStore.bufferAheadSecs}s ({playerStore.prefetchedSegments} prefetched)</div>
						{#if currentMediaDetails?.version}
							<div><span class="text-slate-400">Source:</span> {currentMediaDetails.version.width}x{currentMediaDetails.version.height} ({currentMediaDetails.version.resolution})</div>
							<div><span class="text-slate-400">Codec/HDR:</span> {currentMediaDetails.version.video_codec.toUpperCase()} / {currentMediaDetails.version.hdr || 'SDR'}</div>
							<div><span class="text-slate-400">Bitrate:</span> {(currentMediaDetails.version.bitrate_kbps / 1000).toFixed(2)} Mbps</div>
							<div><span class="text-slate-400">Tracks:</span> {currentMediaDetails.version.audio_streams.length} audio, {currentMediaDetails.version.subtitle_streams.length} subtitle(s)</div>
						{/if}
						{#if currentMediaDetails?.fileName}
							<div class="pt-1 border-t border-slate-800 break-all text-blue-300"><span class="text-slate-400">File:</span> {currentMediaDetails.fileName}</div>
						{/if}
					</div>
				</div>
			{/if}

			<!-- Slide-over Collection / Up Next Drawer -->
			{#if isQueueOpen}
				<div data-umh-popover class="pointer-events-auto self-end w-full sm:w-96 max-h-[60dvh] bg-slate-950/95 border border-slate-700 rounded-2xl shadow-2xl overflow-hidden flex flex-col">
					<div class="px-4 py-3 border-b border-slate-800 flex items-center justify-between gap-2">
						<span class="text-xs font-bold uppercase tracking-wider text-slate-200 truncate">
							{playerStore.activeQueueName || 'Collection & Up Next'} ({collectionQueue.length})
						</span>
						<div class="flex items-center gap-2 shrink-0">
							<button
								type="button"
								onclick={() => { playerStore.autoAdvanceQueue = !playerStore.autoAdvanceQueue; }}
								class="px-2 py-0.5 rounded text-[10px] font-semibold border transition-colors {playerStore.autoAdvanceQueue ? 'bg-emerald-500/20 text-emerald-300 border-emerald-500/40' : 'bg-slate-800 text-slate-400 border-slate-700'}"
								aria-label="Toggle auto-advance next item"
							>
								Auto-Next: {playerStore.autoAdvanceQueue ? 'On' : 'Off'}
							</button>
							<button type="button" onclick={() => { isQueueOpen = false; }} class="text-xs text-slate-400 hover:text-white">
								Close
							</button>
						</div>
					</div>
					<div class="overflow-y-auto divide-y divide-slate-800/80 p-1.5">
						{#each collectionQueue as item}
							{@const isActive = item.mediaId === playerStore.mediaId}
							<button
								type="button"
								onclick={() => playCollectionItem(item)}
								class="w-full flex items-center gap-3 p-2 rounded-xl text-left transition-colors {isActive ? 'bg-blue-600/25 border border-blue-500/40' : 'hover:bg-slate-800/80'}"
							>
								<img
									src={mediaApi.getThumbnailUrl(item.mediaId)}
									alt={item.title}
									class="w-16 h-10 object-cover rounded-lg bg-slate-800 shrink-0"
									loading="lazy"
								/>
								<div class="min-w-0 flex-1">
									<div class="text-xs font-semibold text-white truncate">{item.title}</div>
									<div class="text-[11px] text-slate-400 truncate">
										{item.subtitle} · {mediaStore.formatDuration(item.durationSecs)}
									</div>
								</div>
								{#if isActive}
									<span class="text-[10px] font-bold px-1.5 py-0.5 rounded bg-blue-500 text-white shrink-0">Playing</span>
								{/if}
							</button>
						{/each}
					</div>
				</div>
			{/if}

			<!-- Center Play Indicator (when paused) -->
			{#if playerStore.status === 'paused'}
				<div class="flex items-center justify-center pointer-events-none">
					<div class="w-20 h-20 rounded-full bg-blue-600/80 text-white flex items-center justify-center shadow-2xl backdrop-blur-md">
						<svg class="w-10 h-10 ml-1 fill-current" viewBox="0 0 24 24">
							<path d="M8 5v14l11-7z" />
						</svg>
					</div>
				</div>
			{/if}

			<!-- Bottom Control Panel -->
			{#if !isControlsLocked}
			<div
				class="pointer-events-auto p-4 -m-6 mt-0 space-y-3 {playerStore.skin === 'minimal'
					? 'bg-gradient-to-t from-black/75 via-black/30 to-transparent'
					: playerStore.skin === 'theater'
						? 'bg-slate-950/92 border-t border-white/10 rounded-t-2xl mx-0 mb-0 px-5 py-3.5'
						: 'bg-gradient-to-t from-black/90 via-black/50 to-transparent'}"
			>
				<!-- Scrubber / Timeline with smooth drag trickplay preview & live encoded frontier indicator -->
				<div
					class="relative flex items-center group/scrubber cursor-pointer pt-5"
					role="presentation"
					onpointerenter={(e) => {
						isHoveringScrubber = true;
						updateScrubberHover(e);
					}}
					onpointermove={updateScrubberHover}
					onpointerleave={() => {
						isHoveringScrubber = false;
					}}
				>
					{#if (isScrubbing || isHoveringScrubber) && playerStore.duration > 0}
						<div
							class="umh-trickplay-preview absolute bottom-full mb-2 -translate-x-1/2 w-40 overflow-hidden rounded-lg bg-slate-950 border border-white/20 shadow-2xl pointer-events-none z-20"
							style="left: {Math.min(92, Math.max(8, (previewTime / playerStore.duration) * 100))}%"
						>
							{#if trickplaySrc && !trickplayFailed}
								<img
									src={trickplaySrc}
									alt="Preview at {formatCastTime(previewTime)}"
									class="w-full aspect-video object-cover bg-slate-900"
									onerror={() => {
										trickplayFailed = true;
									}}
								/>
							{/if}
							<div class="px-2 py-1 text-center text-[11px] font-mono font-bold text-white bg-slate-900/95">
								{formatCastTime(previewTime)}
							</div>
						</div>
					{/if}
					{#if playerStore.duration > 0 && bufferedSecs > 0}
						<div
							class="absolute left-0 bottom-0.5 h-1.5 bg-blue-400/35 rounded-lg pointer-events-none"
							style="width: {Math.min(100, Math.round((bufferedSecs / playerStore.duration) * 100))}%"
						></div>
					{/if}
					<input
						type="range"
						min="0"
						max={playerStore.duration || 100}
						step="0.5"
						value={isScrubbing ? scrubTime : playerStore.currentTime}
						onpointerdown={() => { isScrubbing = true; scrubTime = playerStore.currentTime; }}
						oninput={(e) => {
							const target = e.target as HTMLInputElement;
							isScrubbing = true;
							scrubTime = parseFloat(target.value);
						}}
						onchange={(e) => {
							const target = e.target as HTMLInputElement;
							const val = parseFloat(target.value);
							isScrubbing = false;
							seek(val);
						}}
						onpointerup={() => {
							if (isScrubbing) {
								isScrubbing = false;
								seek(scrubTime);
							}
						}}
						class="relative z-10 w-full h-1.5 bg-slate-700/80 rounded-lg appearance-none cursor-pointer accent-blue-500 hover:h-2.5 transition-all duration-150 focus:outline-none"
						aria-label="Playback scrubber"
					/>
				</div>

				<!-- Action Buttons & Badges -->
				<div class="flex flex-wrap items-center justify-between gap-2 text-white text-xs">
					<!-- Left Section: Play/Pause, Skips, Time -->
					<div class="flex items-center gap-1 sm:gap-2.5 min-w-0">
						<!-- Play / Pause -->
						<button
							type="button"
							class="w-9 h-9 shrink-0 rounded-full flex items-center justify-center bg-white/10 hover:bg-white/25 transition-colors focus:outline-none focus:ring-2 focus:ring-blue-400"
							onclick={handleVideoClick}
							aria-label={playerStore.status === 'playing' ? 'Pause' : 'Play'}
						>
							{#if playerStore.status === 'playing'}
								<svg class="w-4 h-4 fill-current" viewBox="0 0 24 24">
									<path d="M6 19h4V5H6v14zm8-14v14h4V5h-4z" />
								</svg>
							{:else}
								<svg class="w-4 h-4 ml-0.5 fill-current" viewBox="0 0 24 24">
									<path d="M8 5v14l11-7z" />
								</svg>
							{/if}
						</button>

						<!-- Prev Video -->
						{#if prevQueueItem || playerStore.playbackHistory.length > 0}
							<button
								type="button"
								class="p-1.5 text-slate-300 hover:text-white transition-colors"
								onclick={handleGoBackPrevious}
								aria-label="Previous video"
								title={playerStore.playbackHistory.length > 0 ? 'Go Back to Previous Video' : `Previous: ${prevQueueItem?.title || ''}`}
							>
								<svg class="w-4 h-4 fill-current" viewBox="0 0 24 24">
									<path d="M6 6h2v12H6zm3.5 6l8.5 6V6z" />
								</svg>
							</button>
						{/if}

						<!-- Skip -30s -->
						<button
							type="button"
							class="hidden md:inline-flex px-1.5 py-1 rounded bg-white/10 hover:bg-white/20 text-[10px] font-mono text-slate-200 transition-colors"
							onclick={() => seekRelative(-30)}
							aria-label="Rewind 30 seconds"
							title="Rewind 30 seconds"
						>
							-30s
						</button>

						<!-- Skip -10s -->
						<button
							type="button"
							class="p-2 text-slate-300 hover:text-white transition-colors"
							onclick={() => seekRelative(-10)}
							aria-label="Rewind 10 seconds"
						>
							<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12.066 11.2a1 1 0 000 1.6l5.334 4A1 1 0 0019 16V8a1 1 0 00-1.6-.8l-5.334 4zM4.066 11.2a1 1 0 000 1.6l5.334 4A1 1 0 0011 16V8a1 1 0 00-1.6-.8l-5.334 4z" />
							</svg>
						</button>

						<!-- Skip +10s -->
						<button
							type="button"
							class="p-2 text-slate-300 hover:text-white transition-colors"
							onclick={() => seekRelative(10)}
							aria-label="Fast forward 10 seconds"
						>
							<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M11.933 12.8a1 1 0 000-1.6L6.6 7.2A1 1 0 005 8v8a1 1 0 001.6.8l5.333-4zM19.933 12.8a1 1 0 000-1.6l-5.333-4A1 1 0 0013 8v8a1 1 0 001.6.8l5.333-4z" />
							</svg>
						</button>

						<!-- Skip +30s -->
						<button
							type="button"
							class="hidden md:inline-flex px-1.5 py-1 rounded bg-white/10 hover:bg-white/20 text-[10px] font-mono text-slate-200 transition-colors"
							onclick={() => seekRelative(30)}
							aria-label="Fast forward 30 seconds"
							title="Fast forward 30 seconds"
						>
							+30s
						</button>

						<!-- Next Video -->
						{#if nextQueueItem}
							<button
								type="button"
								class="p-1.5 text-slate-300 hover:text-white transition-colors"
								onclick={() => playCollectionItem(nextQueueItem)}
								aria-label="Next video"
								title="Next: {nextQueueItem.title}"
							>
								<svg class="w-4 h-4 fill-current" viewBox="0 0 24 24">
									<path d="M6 18l8.5-6L6 6v12zM16 6v12h2V6h-2z" />
								</svg>
							</button>
						{/if}

						<!-- Volume Slider -->
						<div class="flex items-center space-x-1.5 group/volume">
							<button
								type="button"
								class="p-2 text-slate-300 hover:text-white transition-colors"
								onclick={toggleMute}
								aria-label={playerStore.isMuted ? 'Unmute' : 'Mute'}
							>
								{#if playerStore.isMuted || playerStore.volume === 0}
									<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
										<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5.586 15H4a1 1 0 01-1-1v-4a1 1 0 011-1h1.586l4.707-4.707C10.923 3.663 12 4.109 12 5v14c0 .891-1.077 1.337-1.707.707L5.586 15z" />
										<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M17 14l2-2m0 0l2-2m-2 2l-2-2m2 2l2 2" />
									</svg>
								{:else}
									<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
										<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15.536 8.464a5 5 0 010 7.072m2.828-9.9a9 9 0 010 12.728M5.586 15H4a1 1 0 01-1-1v-4a1 1 0 011-1h1.586l4.707-4.707C10.923 3.663 12 4.109 12 5v14c0 .891-1.077 1.337-1.707.707L5.586 15z" />
									</svg>
								{/if}
							</button>
							<input
								type="range"
								min="0"
								max="1"
								step="0.05"
								value={playerStore.isMuted ? 0 : playerStore.volume}
								oninput={handleVolumeChange}
								class="hidden sm:block w-16 h-1 bg-slate-700 rounded appearance-none accent-blue-500 cursor-pointer"
								aria-label="Volume slider"
							/>
						</div>

						<!-- Time Display -->
						<div class="text-[11px] sm:text-xs font-mono text-slate-300 ml-1 sm:ml-2 whitespace-nowrap">
							{mediaStore.formatDuration(Math.round(playerStore.currentTime))} / {mediaStore.formatDuration(Math.round(playerStore.duration))}
						</div>
					</div>

					<!-- Right Section: Quality, Subtitles, Audio, Enhance, Speed, Fullscreen -->
					<div class="flex flex-wrap items-center justify-end gap-1.5 sm:gap-2">
						<!-- Subtitles / CC & Styling Menu -->
						<div class="relative" data-umh-popover>
							<button
								type="button"
								class="px-2 py-1 rounded text-xs font-medium transition-colors {playerStore.selectedSubtitleTrackId >= 0 ? 'bg-blue-600/80 text-white border border-blue-400/50' : 'bg-white/10 hover:bg-white/20 text-slate-200'}"
								onclick={() => {
									const next = !isSubtitlesOpen;
									closeAllPopovers();
									isSubtitlesOpen = next;
								}}
								aria-label="Subtitles"
								title="Subtitle Tracks, Appearance & Timing Sync"
							>
								CC{playerStore.selectedSubtitleTrackId >= 0 ? `: ${playerStore.subtitleTracks.find((t) => t.id === playerStore.selectedSubtitleTrackId)?.language?.toUpperCase() || 'On'}` : ''}
							</button>
							{#if isSubtitlesOpen}
								<div class="absolute bottom-full right-0 mb-2 w-72 max-h-80 overflow-y-auto bg-slate-900 border border-slate-700 rounded-xl p-2.5 shadow-2xl space-y-2.5 z-30">
									<div class="space-y-1">
										<p class="text-[10px] font-semibold uppercase tracking-wider text-slate-400 px-1">Tracks</p>
										{#if playerStore.subtitleTracks.length > 0}
											<button
												type="button"
												class="w-full text-left px-2 py-1 rounded text-xs {playerStore.selectedSubtitleTrackId === -1 ? 'bg-blue-600 text-white' : 'hover:bg-slate-800 text-slate-200'}"
												onclick={() => selectSubtitle(-1)}
											>
												Off
											</button>
											{#each playerStore.subtitleTracks as sub}
												<button
													type="button"
													class="w-full text-left px-2 py-1 rounded text-xs truncate {playerStore.selectedSubtitleTrackId === sub.id ? 'bg-blue-600 text-white' : 'hover:bg-slate-800 text-slate-200'}"
													onclick={() => selectSubtitle(sub.id)}
												>
													{sub.label}
												</button>
											{/each}
										{:else}
											<p class="px-2 py-1 text-xs text-slate-400">No subtitle tracks detected for this media.</p>
										{/if}
									</div>

									<div class="border-t border-slate-700/70 pt-2 space-y-2">
										<div class="flex items-center justify-between px-1">
											<p class="text-[10px] font-semibold uppercase tracking-wider text-slate-400">Appearance & Sync</p>
											<button
												type="button"
												class="text-[10px] text-blue-300 hover:underline"
												onclick={() => playerStore.resetSubtitleStyle()}
											>
												Reset
											</button>
										</div>

										<div>
											<p class="text-[10px] text-slate-400 mb-1 px-1">Font Size</p>
											<div class="grid grid-cols-4 gap-1">
												{#each [
													{ val: 'small' as const, label: 'SM' },
													{ val: 'medium' as const, label: 'MD' },
													{ val: 'large' as const, label: 'LG' },
													{ val: 'xlarge' as const, label: 'XL' }
												] as sz}
													<button
														type="button"
														class="px-1.5 py-1 rounded text-[11px] uppercase {playerStore.subtitleStyle.fontSize === sz.val ? 'bg-blue-600 text-white' : 'bg-slate-800 hover:bg-slate-700 text-slate-200'}"
														onclick={() => playerStore.updateSubtitleStyle({ fontSize: sz.val })}
													>
														{sz.label}
													</button>
												{/each}
											</div>
										</div>

										<div class="grid grid-cols-2 gap-2">
											<div>
												<p class="text-[10px] text-slate-400 mb-1 px-1">Color</p>
												<div class="flex gap-1">
													{#each [{ label: 'White', hex: '#ffffff' }, { label: 'Yellow', hex: '#fde047' }, { label: 'Cyan', hex: '#67e8f9' }] as swatch}
														<button
															type="button"
															class="flex-1 py-1 rounded text-[10px] border {playerStore.subtitleStyle.textColor === swatch.hex ? 'border-blue-400 bg-blue-600 text-white' : 'border-slate-700 bg-slate-800 text-slate-200'}"
															onclick={() => playerStore.updateSubtitleStyle({ textColor: swatch.hex })}
														>
															{swatch.label}
														</button>
													{/each}
												</div>
											</div>
											<div>
												<p class="text-[10px] text-slate-400 mb-1 px-1">Backdrop</p>
												<div class="flex gap-1">
													{#each [{ label: '0%', val: 0 }, { label: '55%', val: 0.55 }, { label: '85%', val: 0.85 }] as op}
														<button
															type="button"
															class="flex-1 py-1 rounded text-[10px] border {playerStore.subtitleStyle.bgOpacity === op.val ? 'border-blue-400 bg-blue-600 text-white' : 'border-slate-700 bg-slate-800 text-slate-200'}"
															onclick={() => playerStore.updateSubtitleStyle({ bgOpacity: op.val })}
														>
															{op.label}
														</button>
													{/each}
												</div>
											</div>
										</div>

										<div>
											<p class="text-[10px] text-slate-400 mb-1 px-1">Edge Style</p>
											<div class="grid grid-cols-3 gap-1">
												{#each ['shadow', 'outline', 'none'] as edge}
													<button
														type="button"
														class="px-1.5 py-1 rounded text-[10px] capitalize {playerStore.subtitleStyle.edgeStyle === edge ? 'bg-blue-600 text-white' : 'bg-slate-800 hover:bg-slate-700 text-slate-200'}"
														onclick={() => playerStore.updateSubtitleStyle({ edgeStyle: edge as 'shadow' | 'outline' | 'none' })}
													>
														{edge}
													</button>
												{/each}
											</div>
										</div>

										<div>
											<div class="flex items-center justify-between px-1 mb-1">
												<span class="text-[10px] text-slate-400">Timing Offset</span>
												<span class="text-[10px] font-mono text-slate-200">{playerStore.subtitleStyle.offsetMs >= 0 ? `+${playerStore.subtitleStyle.offsetMs}` : playerStore.subtitleStyle.offsetMs} ms</span>
											</div>
											<div class="grid grid-cols-4 gap-1">
												<button type="button" class="px-1 py-1 rounded text-[10px] bg-slate-800 hover:bg-slate-700 text-slate-200" onclick={() => playerStore.updateSubtitleStyle({ offsetMs: playerStore.subtitleStyle.offsetMs - 500 })}>-500ms</button>
												<button type="button" class="px-1 py-1 rounded text-[10px] bg-slate-800 hover:bg-slate-700 text-slate-200" onclick={() => playerStore.updateSubtitleStyle({ offsetMs: playerStore.subtitleStyle.offsetMs - 100 })}>-100ms</button>
												<button type="button" class="px-1 py-1 rounded text-[10px] bg-slate-800 hover:bg-slate-700 text-slate-200" onclick={() => playerStore.updateSubtitleStyle({ offsetMs: playerStore.subtitleStyle.offsetMs + 100 })}>+100ms</button>
												<button type="button" class="px-1 py-1 rounded text-[10px] bg-slate-800 hover:bg-slate-700 text-slate-200" onclick={() => playerStore.updateSubtitleStyle({ offsetMs: playerStore.subtitleStyle.offsetMs + 500 })}>+500ms</button>
											</div>
										</div>
									</div>
								</div>
							{/if}
						</div>

						<!-- Dynamic Audio Track Menu -->
						{#if playerStore.audioTracks.length > 0}
							{@const activeAudio = playerStore.audioTracks.find((t) => t.id === playerStore.selectedAudioTrackId) ?? playerStore.audioTracks[0]}
							{@const activeAudioIdx = playerStore.audioTracks.findIndex((t) => t.id === activeAudio?.id)}
							<div class="relative" data-umh-popover>
								<button
									type="button"
									class="px-2.5 py-1 rounded text-xs font-medium transition-colors {playerStore.audioTracks.length > 1 ? 'bg-blue-600/35 hover:bg-blue-600/55 border border-blue-400/40 text-white' : 'bg-white/10 hover:bg-white/20 text-slate-200'}"
									onclick={() => {
										const next = !isAudioOpen;
										closeAllPopovers();
										isAudioOpen = next;
									}}
									aria-label="Audio track"
									title="Select Audio Stream ({playerStore.audioTracks.length} available)"
								>
									Audio: {activeAudio?.label?.split(' • ')[0] || activeAudio?.language?.toUpperCase() || `#${playerStore.selectedAudioTrackId}`}{playerStore.audioTracks.length > 1 ? ` (${activeAudioIdx + 1}/${playerStore.audioTracks.length})` : ''}
								</button>
								{#if isAudioOpen}
									<div class="absolute bottom-full right-0 mb-2 w-64 max-h-60 overflow-y-auto bg-slate-900 border border-slate-700 rounded-xl p-2 shadow-2xl space-y-1 z-30">
										<p class="px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-slate-400">
											Audio Streams ({playerStore.audioTracks.length})
										</p>
										{#each playerStore.audioTracks as aud}
											<button
												type="button"
												class="w-full text-left px-2.5 py-1.5 rounded-lg text-xs truncate {playerStore.selectedAudioTrackId === aud.id ? 'bg-blue-600 text-white font-semibold' : 'hover:bg-slate-800 text-slate-200'}"
												onclick={() => { void selectAudio(aud.id); }}
											>
												{aud.label}
											</button>
										{/each}
									</div>
								{/if}
							</div>
						{/if}

						<!-- Quality Dropdown -->
						{#if playerStore.qualityLevels.length > 0}
							<div class="relative" data-umh-popover>
								<button
									type="button"
									class="px-2 py-1 rounded bg-white/10 hover:bg-white/20 text-xs font-medium transition-colors"
									onclick={() => {
										const next = !isSettingsOpen;
										closeAllPopovers();
										isSettingsOpen = next;
									}}
								>
									{playerStore.selectedQualityIndex === -1
										? `Auto (${playerStore.activeQualityLabel})`
										: playerStore.qualityLevels[playerStore.selectedQualityIndex]?.label || 'Quality'}
								</button>
								{#if isSettingsOpen}
									<div class="absolute bottom-full right-0 mb-2 w-44 max-h-60 overflow-y-auto bg-slate-900 border border-slate-700 rounded-xl p-1.5 shadow-2xl space-y-1 z-30">
										<button
											type="button"
											class="w-full text-left px-2.5 py-1.5 rounded-lg text-xs {playerStore.selectedQualityIndex === -1 ? 'bg-blue-600 text-white font-semibold' : 'hover:bg-slate-800 text-slate-200'}"
											onclick={() => changeQuality(-1)}
										>
											Auto (ABR)
										</button>
										{#each playerStore.qualityLevels as q}
											<button
												type="button"
												class="w-full text-left px-2.5 py-1.5 rounded-lg text-xs whitespace-nowrap {playerStore.selectedQualityIndex === q.index ? 'bg-blue-600 text-white font-semibold' : 'hover:bg-slate-800 text-slate-200'}"
												onclick={() => changeQuality(q.index)}
											>
												{q.label}
											</button>
										{/each}
									</div>
								{/if}
							</div>
						{/if}

						<!-- Video Picture Presets & TV Color Fix Popover -->
						<div class="relative" data-umh-popover>
							<button
								type="button"
								class="px-2 py-1 rounded text-xs font-medium transition-colors {playerStore.pictureSettings.preset !== 'original' || playerStore.pictureSettings.swapRedBlue ? 'bg-amber-600/85 text-white border border-amber-400/60' : 'bg-white/10 hover:bg-white/20 text-slate-200'}"
								onclick={() => {
									const next = !isPictureOpen;
									closeAllPopovers();
									isPictureOpen = next;
								}}
								aria-label="Picture Presets & Color Fix"
								title="Video Picture Presets, Brightness/Contrast/Saturation & TV R/B Color Fix"
							>
								Picture: {VIDEO_PICTURE_PRESETS.find((p) => p.id === playerStore.pictureSettings.preset)?.label || 'Custom'}
							</button>
							{#if isPictureOpen}
								<div class="absolute bottom-full right-0 mb-2 w-72 bg-slate-900 border border-slate-700 rounded-xl p-3 shadow-2xl space-y-2.5 z-30">
									<div class="flex items-center justify-between">
										<p class="text-[11px] font-bold text-white uppercase tracking-wider">Video Presets</p>
										<button type="button" class="text-[10px] text-blue-300 hover:underline" onclick={() => playerStore.resetPictureSettings()}>Reset</button>
									</div>
									<div class="grid grid-cols-2 gap-1.5">
										{#each VIDEO_PICTURE_PRESETS as preset}
											<button
												type="button"
												onclick={() => playerStore.applyPicturePreset(preset.id)}
												class="px-2 py-1.5 rounded-lg text-[11px] font-semibold border text-left transition-colors {playerStore.pictureSettings.preset === preset.id ? 'bg-blue-600 text-white border-blue-400' : 'bg-slate-800 hover:bg-slate-700 text-slate-200 border-slate-700'}"
												title={preset.description}
											>
												{preset.label}
											</button>
										{/each}
									</div>
									<div class="border-t border-slate-700/70 pt-2 space-y-2">
										<label class="block space-y-0.5">
											<span class="flex justify-between text-[10px] text-slate-300"><span>Brightness</span><span class="font-mono">{playerStore.pictureSettings.brightness}%</span></span>
											<input type="range" min="50" max="150" value={playerStore.pictureSettings.brightness} oninput={(e) => playerStore.updatePictureSettings({ brightness: Number((e.target as HTMLInputElement).value) })} class="w-full h-1 accent-blue-500" />
										</label>
										<label class="block space-y-0.5">
											<span class="flex justify-between text-[10px] text-slate-300"><span>Contrast</span><span class="font-mono">{playerStore.pictureSettings.contrast}%</span></span>
											<input type="range" min="50" max="150" value={playerStore.pictureSettings.contrast} oninput={(e) => playerStore.updatePictureSettings({ contrast: Number((e.target as HTMLInputElement).value) })} class="w-full h-1 accent-blue-500" />
										</label>
										<label class="block space-y-0.5">
											<span class="flex justify-between text-[10px] text-slate-300"><span>Saturation</span><span class="font-mono">{playerStore.pictureSettings.saturation}%</span></span>
											<input type="range" min="0" max="200" value={playerStore.pictureSettings.saturation} oninput={(e) => playerStore.updatePictureSettings({ saturation: Number((e.target as HTMLInputElement).value) })} class="w-full h-1 accent-blue-500" />
										</label>
										<label class="flex items-center justify-between pt-1 cursor-pointer">
											<span class="text-[11px] text-amber-200 font-medium">TV Color Fix (Swap Red/Blue)</span>
											<input type="checkbox" checked={playerStore.pictureSettings.swapRedBlue} onchange={(e) => playerStore.updatePictureSettings({ swapRedBlue: (e.target as HTMLInputElement).checked })} class="accent-amber-500 w-4 h-4" />
										</label>
									</div>
								</div>
							{/if}
						</div>

						<!-- Aspect Ratio (Fit / Fill / Stretch) -->
						<button
							type="button"
							class="px-2 py-1 rounded bg-white/10 hover:bg-white/20 text-xs font-medium transition-colors"
							onclick={() => playerStore.cycleAspectMode()}
							title="Aspect Ratio / Zoom (Fit / Crop Fill / Stretch)"
						>
							{playerStore.aspectMode === 'cover' ? 'Zoom' : playerStore.aspectMode === 'fill' ? 'Stretch' : 'Fit'}
						</button>

						<!-- Loop Toggle -->
						<button
							type="button"
							class="px-2 py-1 rounded text-xs font-medium transition-colors {playerStore.isLooping ? 'bg-blue-600/80 text-white border border-blue-400/50' : 'bg-white/10 hover:bg-white/20 text-slate-200'}"
							onclick={() => playerStore.toggleLoop()}
							title="Loop current video"
						>
							Loop
						</button>

						<!-- Player Skin Selector (Cinema / Minimal / Theater) -->
						<button
							type="button"
							class="px-2 py-1 rounded bg-white/10 hover:bg-white/20 text-xs font-medium capitalize transition-colors"
							onclick={() => playerStore.cycleSkin()}
							aria-label="Switch Player Skin"
							title="Player Skin: Cinema / Minimal / Theater"
						>
							Skin: {playerStore.skin}
						</button>

						<!-- GPU Detail / Sharpen Enhancer Toggle -->
						<button
							type="button"
							class="px-2 py-1 rounded text-xs font-medium transition-colors {playerStore.isUpscaleActive ? 'bg-indigo-600/80 text-white border border-indigo-400/50' : 'bg-white/10 hover:bg-white/20 text-slate-200'}"
							onclick={() => playerStore.cycleUpscaleMode()}
							aria-label="Toggle GPU Detail Enhancer"
							title="Client GPU Edge-Adaptive Sharpening (Auto enables on 240p-480p streams)"
						>
							Enhance: {playerStore.upscaleMode === 'auto' ? 'Auto' : playerStore.upscaleMode === 'on' ? 'On' : 'Off'}
						</button>

						{#if playerStore.capabilities?.upscaling?.server_ai_upscaling?.startsWith('opt_in')}
							<button
								type="button"
								class="px-2 py-1 rounded text-xs font-medium transition-colors {playerStore.serverUpscale ? 'bg-emerald-600/80 text-white border border-emerald-400/50' : 'bg-white/10 hover:bg-white/20 text-slate-200'}"
								onclick={() => void playerStore.toggleServerUpscale()}
								aria-label="Toggle Server HQ Upscale"
								title="Opt-in Host Lanczos/libplacebo Upscaling ({playerStore.capabilities.upscaling.server_ai_upscaling})"
							>
								Server HQ: {playerStore.serverUpscale ? 'On' : 'Off'}
							</button>
						{/if}

						<!-- Speed Selector -->
						<button
							type="button"
							class="px-2 py-1 rounded bg-white/10 hover:bg-white/20 text-xs font-mono transition-colors"
							onclick={() => {
								const rates = [0.75, 1.0, 1.25, 1.5, 2.0];
								const curIdx = rates.indexOf(playerStore.playbackRate);
								const nextRate = rates[(curIdx + 1) % rates.length];
								changePlaybackRate(nextRate);
							}}
							title="Playback Speed"
						>
							{playerStore.playbackRate}x
						</button>

						<!-- Cast to TV / Receiver Picker -->
						<button
							type="button"
							class="flex items-center gap-1 px-2 py-1 rounded text-xs font-medium whitespace-nowrap shrink-0 transition-colors {castStore.selectedTarget
								? 'bg-indigo-600/80 text-white border border-indigo-400/50'
								: 'bg-white/10 hover:bg-white/20 text-slate-200'}"
							onclick={() => castStore.openPicker(true)}
							aria-label="Cast to TV"
							title={castStore.selectedTarget ? `Cast Target: ${castStore.selectedTarget.name}` : 'Select LAN TV or Cast Receiver'}
						>
							<svg class="w-3.5 h-3.5 shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M2 16.1A5 5 0 015.9 20M2 12.05A9 9 0 019.95 20M2 8V6a2 2 0 012-2h16a2 2 0 012 2v12a2 2 0 01-2 2h-6" />
							</svg>
							<span class="hidden sm:inline max-w-[96px] truncate">
								{castStore.selectedTarget ? castStore.selectedTarget.name : 'Cast'}
							</span>
						</button>

						<!-- Picture-in-Picture Toggle -->
						<button
							type="button"
							disabled={!canUsePip}
							class="px-2 py-1 rounded text-xs font-medium transition-colors disabled:opacity-40 disabled:cursor-not-allowed {playerStore.isPipActive ? 'bg-blue-600/80 text-white border border-blue-400/50' : 'bg-white/10 hover:bg-white/20 text-slate-200'}"
							onclick={() => void togglePip()}
							aria-label="Toggle Picture-in-Picture"
							title={canUsePip ? 'Picture-in-Picture (P)' : 'Picture-in-Picture is unsupported in this browser'}
						>
							PiP
						</button>

						<!-- Fullscreen Toggle -->
						<button
							type="button"
							class="p-2 text-slate-300 hover:text-white transition-colors"
							onclick={toggleFullscreen}
							aria-label="Toggle Fullscreen"
						>
							{#if playerStore.isFullscreen}
								<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
									<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 9L4 4m0 0l5 0m-5 0l0 5m11 0l5-5m0 0l-5 0m5 0l0 5M9 15l-5 5m0 0l5 0m-5 0l0-5m11 0l5 5m0 0l-5 0m5 0l0-5" />
								</svg>
							{:else}
								<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
									<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 8V4m0 0h4M4 4l5 5m11-5h-4m4 0v4m0 0l-5-5m-7 11l-5 5m0 0h4m-4 0v-4m16 4v-4m0 4h-4" />
								</svg>
							{/if}
						</button>
					</div>
				</div>
			</div>
			{/if}
		</div>

		{#if isShortcutsOpen}
			<div class="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
				<div
					use:focusTrap={{ onClose: () => { isShortcutsOpen = false; } }}
					role="dialog"
					aria-modal="true"
					aria-labelledby="umh-player-shortcuts-title"
					class="w-full max-w-md rounded-2xl bg-slate-900 border border-slate-700 p-5 shadow-2xl space-y-4 pointer-events-auto"
				>
					<div class="flex items-center justify-between">
						<h3 id="umh-player-shortcuts-title" class="text-base font-bold text-white">
							Player Keyboard Shortcuts
						</h3>
						<button
							type="button"
							class="px-2 py-1 rounded bg-white/10 hover:bg-white/20 text-xs text-white"
							onclick={() => { isShortcutsOpen = false; }}
							aria-label="Close shortcuts dialog"
						>
							Close
						</button>
					</div>
					<div class="grid grid-cols-2 gap-2 text-xs">
						{#each [
							{ key: 'Space / K', action: 'Play / Pause' },
							{ key: 'Left / Right', action: 'Seek - / + 10s' },
							{ key: 'Up / Down', action: 'Volume + / - 10%' },
							{ key: 'M', action: 'Mute / Unmute' },
							{ key: 'F', action: 'Toggle Fullscreen' },
							{ key: 'P', action: 'Picture-in-Picture' },
							{ key: 'S', action: 'Cycle Player Skin' },
							{ key: '?', action: 'Toggle Shortcuts Help' },
							{ key: 'Esc', action: 'Close Modal / Player' }
						] as row}
							<div class="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-slate-800/80 border border-slate-700/70">
								<span class="text-slate-300">{row.action}</span>
								<kbd class="px-1.5 py-0.5 rounded bg-slate-950 border border-slate-700 font-mono text-[10px] text-white">{row.key}</kbd>
							</div>
						{/each}
					</div>
				</div>
			</div>
		{/if}
	</div>
{/if}
