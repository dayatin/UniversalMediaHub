<script lang="ts">
	import { onMount, onDestroy } from 'svelte';
	import Hls from 'hls.js';
	import { playerStore } from '../../stores/player.svelte';
	import { streamingApi } from '../../api/streaming';
	import { mediaStore } from '../../stores/media.svelte';
	import Button from '../Button.svelte';

	let videoElement = $state<HTMLVideoElement | null>(null);
	let containerElement = $state<HTMLDivElement | null>(null);
	let hlsInstance: Hls | null = null;
	let isScrubbing = $state<boolean>(false);
	let scrubTime = $state<number>(0);
	let isSettingsOpen = $state<boolean>(false);
	let isSubtitlesOpen = $state<boolean>(false);
	let isAudioOpen = $state<boolean>(false);

	let initializedSessionId: string | null = null;

	onMount(() => {
		window.addEventListener('keydown', handleKeydown);
	});

	onDestroy(() => {
		window.removeEventListener('keydown', handleKeydown);
		cleanupPlayer();
	});

	$effect(() => {
		const sessionId = playerStore.activeSession?.id ?? null;
		const el = videoElement;
		if (sessionId && el) {
			if (initializedSessionId !== sessionId) {
				initializedSessionId = sessionId;
				cleanupPlayer();
				setupPlayer();
			}
		} else if (!sessionId && initializedSessionId !== null) {
			initializedSessionId = null;
			cleanupPlayer();
		}
	});

	function setupPlayer() {
		if (!videoElement || !playerStore.activeSession) return;

		const session = playerStore.activeSession;
		const masterUrl = streamingApi.getMasterPlaylistUrl(session.id);

		if (session.category === 'DirectPlay') {
			// Direct Progressive streaming fallback
			const directUrl = streamingApi.getDirectStreamUrl(session.media_id, session.version_id);
			videoElement.src = directUrl;
			videoElement.load();
			void videoElement.play().catch(() => { playerStore.status = 'paused'; });
		} else if (Hls.isSupported()) {
			hlsInstance = new Hls({
				enableWorker: true,
				lowLatencyMode: false,
				backBufferLength: 60,
				maxBufferLength: 30
			});

			hlsInstance.loadSource(masterUrl);
			hlsInstance.attachMedia(videoElement);

			hlsInstance.on(Hls.Events.MANIFEST_PARSED, (_, data) => {
				playerStore.qualityLevels = data.levels.map((lvl, idx) => ({
					index: idx,
					label: `${lvl.height}p`,
					bitrate: lvl.bitrate,
					width: lvl.width,
					height: lvl.height
				}));

				if (playerStore.currentTime > 0) {
					videoElement!.currentTime = playerStore.currentTime;
				}

				void videoElement!.play().catch(() => { playerStore.status = 'paused'; });
			});

			hlsInstance.on(Hls.Events.ERROR, (_, data) => {
				if (data.fatal) {
					switch (data.type) {
						case Hls.ErrorTypes.NETWORK_ERROR:
							hlsInstance?.startLoad();
							break;
						case Hls.ErrorTypes.MEDIA_ERROR:
							hlsInstance?.recoverMediaError();
							break;
						default:
							playerStore.status = 'error';
							playerStore.errorMessage = `HLS Fatal Error: ${data.details}`;
							cleanupPlayer();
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
		playerStore.currentTime = videoElement.currentTime;
		if (videoElement.duration && !isNaN(videoElement.duration)) {
			playerStore.duration = videoElement.duration;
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
		const target = Math.max(0, Math.min(seconds, playerStore.duration || 0));
		videoElement.currentTime = target;
		playerStore.currentTime = target;
		playerStore.resetControlsTimeout();
	}

	function seekRelative(deltaSecs: number) {
		if (!videoElement) return;
		seek(videoElement.currentTime + deltaSecs);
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
		cleanupPlayer();
		void playerStore.stopAndClose();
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
		bind:this={containerElement}
		class="fixed inset-0 z-50 bg-black flex items-center justify-center select-none overflow-hidden font-sans group"
		role="region"
		aria-label="Media Player"
		onmousemove={() => playerStore.resetControlsTimeout()}
	>
		<!-- Native HTML5 Video Element -->
		<video
			bind:this={videoElement}
			class="w-full h-full object-contain cursor-pointer"
			playsinline
			ontimeupdate={handleTimeUpdate}
			onwaiting={() => { playerStore.status = 'buffering'; }}
			onplaying={() => { playerStore.status = 'playing'; }}
			onpause={() => { playerStore.status = 'paused'; }}
			onended={() => {
				playerStore.status = 'ended';
				void playerStore.sendHeartbeat();
			}}
			onclick={togglePlay}
		>
			{#if playerStore.selectedSubtitleTrackId >= 0 && playerStore.mediaId}
				<track
					kind="subtitles"
					src={streamingApi.getSubtitleUrl(playerStore.mediaId, playerStore.selectedSubtitleTrackId)}
					default
				/>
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

		<!-- Controls Overlay Layer (auto-hides on inactivity) -->
		<div
			class="absolute inset-0 flex flex-col justify-between p-6 pointer-events-none transition-opacity duration-300 {playerStore.isControlsVisible ? 'opacity-100' : 'opacity-0'}"
		>
			<!-- Top Header Bar -->
			<div class="flex items-center justify-between pointer-events-auto bg-gradient-to-b from-black/80 via-black/40 to-transparent p-4 -m-6 mb-0">
				<div class="space-y-0.5">
					<h1 class="text-lg font-bold text-white drop-shadow-md">
						{playerStore.title || 'Playing Media'}
					</h1>
					{#if playerStore.subtitle}
						<p class="text-xs text-blue-300 font-medium drop-shadow-md">
							{playerStore.subtitle}
						</p>
					{/if}
				</div>

				<div class="flex items-center space-x-3">
					<div class="px-2 py-0.5 rounded text-[11px] font-bold bg-blue-500/20 text-blue-400 border border-blue-500/30">
						{playerStore.activeSession?.category || 'HLS ABR'}
					</div>
					<button
						type="button"
						class="w-10 h-10 rounded-full flex items-center justify-center bg-white/10 hover:bg-white/20 text-white transition-colors focus:outline-none focus:ring-2 focus:ring-white"
						onclick={handleClose}
						aria-label="Close video player"
					>
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
						</svg>
					</button>
				</div>
			</div>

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
				<!-- Scrubber / Timeline -->
				<div class="relative flex items-center group/scrubber cursor-pointer">
					<input
						type="range"
						min="0"
						max={playerStore.duration || 100}
						step="0.5"
						value={playerStore.currentTime}
						oninput={(e) => {
							const target = e.target as HTMLInputElement;
							seek(parseFloat(target.value));
						}}
						class="w-full h-1.5 bg-slate-700/80 rounded-lg appearance-none cursor-pointer accent-blue-500 hover:h-2.5 transition-all duration-150 focus:outline-none"
						aria-label="Playback scrubber"
					/>
				</div>

				<!-- Action Buttons & Badges -->
				<div class="flex items-center justify-between text-white text-xs">
					<!-- Left Section: Play/Pause, Skips, Time -->
					<div class="flex items-center space-x-3">
						<!-- Play / Pause -->
						<button
							type="button"
							class="w-9 h-9 rounded-full flex items-center justify-center bg-white/10 hover:bg-white/25 transition-colors focus:outline-none focus:ring-2 focus:ring-blue-400"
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
								class="w-16 h-1 bg-slate-700 rounded appearance-none accent-blue-500 cursor-pointer"
								aria-label="Volume slider"
							/>
						</div>

						<!-- Time Display -->
						<div class="text-xs font-mono text-slate-300 ml-2">
							{mediaStore.formatDuration(Math.round(playerStore.currentTime))} / {mediaStore.formatDuration(Math.round(playerStore.duration))}
						</div>
					</div>

					<!-- Right Section: Quality, Subtitles, Audio, Speed, Fullscreen -->
					<div class="flex items-center space-x-2">
						<!-- Quality Dropdown -->
						{#if playerStore.qualityLevels.length > 0}
							<div class="relative">
								<button
									type="button"
									class="px-2 py-1 rounded bg-white/10 hover:bg-white/20 text-xs font-medium transition-colors"
									onclick={() => { isSettingsOpen = !isSettingsOpen; }}
								>
									{playerStore.selectedQualityIndex === -1 ? 'Auto' : playerStore.qualityLevels[playerStore.selectedQualityIndex]?.label || 'Quality'}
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
