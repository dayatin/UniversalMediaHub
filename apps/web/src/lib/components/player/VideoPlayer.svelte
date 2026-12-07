<script lang="ts">
	import { onMount, onDestroy } from 'svelte';
	import Hls from 'hls.js';
	import { playerStore } from '../../stores/player.svelte';
	import { streamingApi } from '../../api/streaming';
	import { api } from '../../api/client';
	import { toast } from '../../stores/toast.svelte';
	import { mediaStore } from '../../stores/media.svelte';
	import { castStore } from '../../stores/casting.svelte';
	import { formatCastTime } from '../../types/casting';
	import { mediaApi } from '../../api/media';
	import Button from '../Button.svelte';

	let videoElement = $state<HTMLVideoElement | null>(null);
	let containerElement = $state<HTMLDivElement | null>(null);
	let hlsInstance: Hls | null = null;
	let isScrubbing = $state<boolean>(false);
	let scrubTime = $state<number>(0);
	let bufferedSecs = $state<number>(0);
	let isSettingsOpen = $state<boolean>(false);
	let isSubtitlesOpen = $state<boolean>(false);
	let isAudioOpen = $state<boolean>(false);
	let isQueueOpen = $state<boolean>(false);
	let suppressPauseSync = false;
	let lastErrorRecoveryAt = 0;

	interface CollectionQueueItem {
		mediaId: string;
		versionId?: string;
		title: string;
		subtitle: string;
		durationSecs: number;
	}

	let collectionQueue = $derived.by<CollectionQueueItem[]>(() => {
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
		const subId = playerStore.selectedSubtitleTrackId;
		if (!el || !el.textTracks) return;
		for (let i = 0; i < el.textTracks.length; i++) {
			el.textTracks[i].mode = subId >= 0 ? 'showing' : 'disabled';
		}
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

		if (session.category === 'DirectPlay') {
			// Direct Progressive streaming with resume offset
			const directUrl = streamingApi.getDirectStreamUrl(session.media_id, session.version_id);
			const relStart = Math.max(0, playerStore.currentTime);
			videoElement.src = directUrl;
			videoElement.addEventListener(
				'loadedmetadata',
				() => {
					if (videoElement && relStart > 0.5 && relStart < (videoElement.duration || Infinity)) {
						videoElement.currentTime = relStart;
					}
					suppressPauseSync = false;
				},
				{ once: true }
			);
			videoElement.load();
			void videoElement.play().catch(() => { playerStore.status = 'paused'; });
		} else if (Hls.isSupported()) {
			const estimatedBps = playerStore.estimateInitialNetworkBps();

			hlsInstance = new Hls({
				enableWorker: true,
				lowLatencyMode: false,
				backBufferLength: 60,
				maxBufferLength: 24,
				maxMaxBufferLength: 60,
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
				if (relStart > 0.5) {
					videoElement!.currentTime = relStart;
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
		playerStore.playbackRate = rate;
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

	function handleClose() {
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
		void playerStore.loadAndPlay(item.mediaId, item.versionId, item.title, item.subtitle);
	}

	function handleKeydown(e: KeyboardEvent) {
		if (!playerStore.activeSession) return;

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
		} else if (e.key === 'Escape') {
			e.preventDefault();
			handleClose();
		}
	}
</script>

{#if playerStore.activeSession}
	<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
	<div
		id="umh-player-root"
		bind:this={containerElement}
		class="umh-video-theater fixed inset-0 z-50 bg-black flex items-center justify-center select-none overflow-hidden font-sans group"
		role="region"
		aria-label="Media Player"
		onmousemove={() => playerStore.resetControlsTimeout()}
	>
		<!-- Zero-copy compositor GPU sharpening SVG filter (Edge-Adaptive Detail Recovery for <=480p ABR) -->
		<svg class="sr-only w-0 h-0" aria-hidden="true">
			<defs>
				<filter id="umh-cas-upscale" color-interpolation-filters="sRGB">
					<feConvolveMatrix
						order="3"
						kernelMatrix="0 -0.22 0 -0.22 1.88 -0.22 0 -0.22 0"
						preserveAlpha="true"
					/>
				</filter>
			</defs>
		</svg>

		<!-- Native HTML5 Video Element -->
		<video
			bind:this={videoElement}
			class="w-full h-full object-contain cursor-pointer"
			style:filter={playerStore.isUpscaleActive ? 'url(#umh-cas-upscale) contrast(1.04) saturate(1.04)' : 'none'}
			playsinline
			ontimeupdate={handleTimeUpdate}
			onwaiting={() => { playerStore.status = 'buffering'; }}
			onplaying={() => { suppressPauseSync = false; playerStore.status = 'playing'; }}
			onpause={() => { if (!suppressPauseSync) playerStore.status = 'paused'; }}
			onended={() => {
				playerStore.status = 'ended';
				void playerStore.sendHeartbeat();
			}}
			onclick={togglePlay}
		>
			{#if playerStore.selectedSubtitleTrackId >= 0 && playerStore.mediaId}
				{#key playerStore.selectedSubtitleTrackId}
					<track
						kind="subtitles"
						srclang={playerStore.subtitleTracks.find((t) => t.id === playerStore.selectedSubtitleTrackId)?.language || 'en'}
						label={playerStore.subtitleTracks.find((t) => t.id === playerStore.selectedSubtitleTrackId)?.label || 'Subtitles'}
						src={streamingApi.getSubtitleUrl(playerStore.mediaId, playerStore.selectedSubtitleTrackId)}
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
					{#if collectionQueue.length > 1}
						<button
							type="button"
							onclick={() => { isQueueOpen = !isQueueOpen; }}
							class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-semibold border transition-colors {isQueueOpen ? 'bg-blue-600 text-white border-blue-400' : 'bg-white/15 hover:bg-white/25 text-white border-white/15'}"
							aria-label="Open collection playlist"
						>
							<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6h16M4 10h16M4 14h10M4 18h6" />
							</svg>
							<span>Collection ({collectionQueue.length})</span>
						</button>
					{/if}
					{#if nextQueueItem}
						<button
							type="button"
							onclick={() => playCollectionItem(nextQueueItem)}
							class="hidden sm:flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-white/15 hover:bg-white/25 text-white text-xs font-semibold border border-white/15 transition-colors"
							title="Play Next: {nextQueueItem.title}"
						>
							<span>Next</span>
							<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 5l7 7-7 7" />
							</svg>
						</button>
					{/if}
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
					</div>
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

			<!-- Slide-over Collection / Up Next Drawer -->
			{#if isQueueOpen}
				<div class="pointer-events-auto self-end w-full sm:w-96 max-h-[60dvh] bg-slate-950/95 border border-slate-700 rounded-2xl shadow-2xl overflow-hidden flex flex-col">
					<div class="px-4 py-3 border-b border-slate-800 flex items-center justify-between">
						<span class="text-xs font-bold uppercase tracking-wider text-slate-200">
							Collection &amp; Up Next ({collectionQueue.length})
						</span>
						<button type="button" onclick={() => { isQueueOpen = false; }} class="text-xs text-slate-400 hover:text-white">
							Close
						</button>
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
			<div class="pointer-events-auto bg-gradient-to-t from-black/90 via-black/50 to-transparent p-4 -m-6 mt-0 space-y-3">
				<!-- Scrubber / Timeline with smooth drag preview & live encoded frontier indicator -->
				<div class="relative flex items-center group/scrubber cursor-pointer pt-5">
					{#if isScrubbing && playerStore.duration > 0}
						<div
							class="absolute -top-3 -translate-x-1/2 px-2 py-0.5 rounded-md bg-slate-900 border border-blue-400/50 text-[11px] font-mono font-bold text-white shadow-lg pointer-events-none whitespace-nowrap"
							style="left: {Math.min(97, Math.max(3, (scrubTime / playerStore.duration) * 100))}%"
						>
							{formatCastTime(scrubTime)}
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
							onclick={togglePlay}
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
						<!-- Subtitles / CC Menu -->
						{#if playerStore.subtitleTracks.length > 0}
							<div class="relative">
								<button
									type="button"
									class="px-2 py-1 rounded text-xs font-medium transition-colors {playerStore.selectedSubtitleTrackId >= 0 ? 'bg-blue-600/80 text-white border border-blue-400/50' : 'bg-white/10 hover:bg-white/20 text-slate-200'}"
									onclick={() => {
										isSubtitlesOpen = !isSubtitlesOpen;
										isAudioOpen = false;
										isSettingsOpen = false;
									}}
									aria-label="Subtitles"
									title="Select Embedded or Sidecar Subtitle Track"
								>
									CC{playerStore.selectedSubtitleTrackId >= 0 ? `: ${playerStore.subtitleTracks.find((t) => t.id === playerStore.selectedSubtitleTrackId)?.language?.toUpperCase() || 'On'}` : ''}
								</button>
								{#if isSubtitlesOpen}
									<div class="absolute bottom-full right-0 mb-2 w-48 max-h-56 overflow-y-auto bg-slate-900 border border-slate-700 rounded-xl p-1.5 shadow-2xl space-y-1">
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
									</div>
								{/if}
							</div>
						{/if}

						<!-- Audio Track Menu -->
						{#if playerStore.audioTracks.length > 0}
							<div class="relative">
								<button
									type="button"
									class="px-2 py-1 rounded bg-white/10 hover:bg-white/20 text-xs font-medium transition-colors"
									onclick={() => {
										isAudioOpen = !isAudioOpen;
										isSubtitlesOpen = false;
										isSettingsOpen = false;
									}}
									aria-label="Audio track"
									title="Select Audio Stream"
								>
									Audio: {playerStore.audioTracks.find((t) => t.id === playerStore.selectedAudioTrackId)?.language?.toUpperCase() || `#${playerStore.selectedAudioTrackId}`}
								</button>
								{#if isAudioOpen}
									<div class="absolute bottom-full right-0 mb-2 w-52 max-h-56 overflow-y-auto bg-slate-900 border border-slate-700 rounded-xl p-1.5 shadow-2xl space-y-1">
										{#each playerStore.audioTracks as aud}
											<button
												type="button"
												class="w-full text-left px-2 py-1 rounded text-xs truncate {playerStore.selectedAudioTrackId === aud.id ? 'bg-blue-600 text-white' : 'hover:bg-slate-800 text-slate-200'}"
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
							<div class="relative">
								<button
									type="button"
									class="px-2 py-1 rounded bg-white/10 hover:bg-white/20 text-xs font-medium transition-colors"
									onclick={() => { isSettingsOpen = !isSettingsOpen; }}
								>
									{playerStore.selectedQualityIndex === -1
										? `Auto (${playerStore.activeQualityLabel})`
										: playerStore.qualityLevels[playerStore.selectedQualityIndex]?.label || 'Quality'}
								</button>
								{#if isSettingsOpen}
									<div class="absolute bottom-full right-0 mb-2 w-36 bg-slate-900 border border-slate-700 rounded-xl p-1.5 shadow-2xl space-y-1">
										<button
											type="button"
											class="w-full text-left px-2 py-1 rounded text-xs {playerStore.selectedQualityIndex === -1 ? 'bg-blue-600 text-white' : 'hover:bg-slate-800 text-slate-200'}"
											onclick={() => changeQuality(-1)}
										>
											Auto (ABR)
										</button>
										{#each playerStore.qualityLevels as q}
											<button
												type="button"
												class="w-full text-left px-2 py-1 rounded text-xs {playerStore.selectedQualityIndex === q.index ? 'bg-blue-600 text-white' : 'hover:bg-slate-800 text-slate-200'}"
												onclick={() => changeQuality(q.index)}
											>
												{q.label} ({Math.round(q.bitrate / 1000)}k)
											</button>
										{/each}
									</div>
								{/if}
							</div>
						{/if}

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
		</div>
	</div>
{/if}
