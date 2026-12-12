<script lang="ts">
	import { onDestroy } from 'svelte';
	import { audioStore, resolveTrackSourceTarget } from '$lib/stores/audio.svelte';
	import { storage } from '$lib/stores/storage.svelte';
	import { playerStore } from '$lib/stores/player.svelte';
	import { api } from '$lib/api/client';
	import { mediaStore } from '$lib/stores/media.svelte';

	let audioEl = $state<HTMLAudioElement | null>(null);
	let activeObjectUrl = $state<string | null>(null);
	let loadedTrackId = $state<string | null>(null);
	let lastHandledSeekNonce = 0;

	function revokeActiveBlob() {
		if (activeObjectUrl && typeof URL.revokeObjectURL === 'function') {
			URL.revokeObjectURL(activeObjectUrl);
		}
		activeObjectUrl = null;
	}

	// Pause background music automatically if full-screen video playback starts
	$effect(() => {
		if (playerStore.status === 'playing' && audioStore.status === 'playing') {
			audioStore.pause();
		}
	});

	// Load and play whenever currentTrack changes
	$effect(() => {
		const track = audioStore.currentTrack;
		if (!track) {
			loadedTrackId = null;
			if (audioEl) {
				audioEl.pause();
				audioEl.removeAttribute('src');
			}
			revokeActiveBlob();
			return;
		}

		if (loadedTrackId === track.id && activeObjectUrl) {
			return;
		}
		loadedTrackId = track.id;

		const controller = new AbortController();
		let cancelled = false;
		const target = resolveTrackSourceTarget(track, storage.roots);
		const token = api.getAccessToken();
		const headers: Record<string, string> = {};
		if (token) headers['Authorization'] = `Bearer ${token}`;

		revokeActiveBlob();
		audioStore.status = 'loading';
		audioStore.errorMessage = null;

		fetch(target.url, { headers, signal: controller.signal })
			.then(async (res) => {
				if (!res.ok) {
					throw new Error(`HTTP ${res.status} loading audio track`);
				}
				const blob = await res.blob();
				if (cancelled || typeof URL.createObjectURL !== 'function') return;
				const url = URL.createObjectURL(blob);
				activeObjectUrl = url;
				if (audioEl) {
					audioEl.src = url;
					audioEl.volume = audioStore.isMuted ? 0 : audioStore.volume;
					await audioEl.play();
					if (!cancelled) {
						audioStore.status = 'playing';
					}
				}
			})
			.catch((err: any) => {
				if (!cancelled && err?.name !== 'AbortError') {
					audioStore.status = 'error';
					audioStore.errorMessage = err?.message || 'Unable to stream audio track';
				}
			});

		return () => {
			cancelled = true;
			controller.abort();
		};
	});

	// Sync play/pause & volume changes onto HTMLAudioElement
	$effect(() => {
		if (!audioEl) return;
		audioEl.volume = audioStore.isMuted ? 0 : audioStore.volume;
		if (audioStore.status === 'paused' && !audioEl.paused) {
			audioEl.pause();
		} else if (audioStore.status === 'playing' && audioEl.paused && activeObjectUrl) {
			void audioEl.play().catch(() => {
				audioStore.status = 'paused';
			});
		}
	});

	// Apply seek requests cleanly
	$effect(() => {
		const nonce = audioStore.seekNonce;
		if (nonce !== lastHandledSeekNonce && audioEl) {
			lastHandledSeekNonce = nonce;
			audioEl.currentTime = audioStore.seekTargetSecs;
		}
	});

	onDestroy(() => {
		revokeActiveBlob();
	});

	let effectiveDuration = $derived(
		audioStore.duration > 0 ? audioStore.duration : (audioStore.currentTrack?.duration_secs ?? 0)
	);
</script>

<!-- Hidden persistent HTMLAudioElement (never unmounts on tab switches) -->
<audio
	bind:this={audioEl}
	ontimeupdate={() => {
		if (audioEl && !isNaN(audioEl.currentTime)) {
			audioStore.currentTime = audioEl.currentTime;
		}
	}}
	ondurationchange={() => {
		if (audioEl && isFinite(audioEl.duration) && audioEl.duration > 0) {
			audioStore.duration = audioEl.duration;
		}
	}}
	onended={() => {
		audioStore.playNext();
	}}
	onpause={() => {
		if (audioStore.status === 'playing') {
			audioStore.status = 'paused';
		}
	}}
	onplay={() => {
		audioStore.status = 'playing';
	}}
	class="hidden"
></audio>

{#if audioStore.currentTrack}
	{@const track = audioStore.currentTrack}
	<div
		class="fixed bottom-16 md:bottom-0 left-0 right-0 z-40 border-t border-edge-strong bg-surface/95 backdrop-blur-xl shadow-2xl pb-[env(safe-area-inset-bottom)]"
		role="region"
		aria-label="Persistent audio mini-player"
		data-testid="audio-mini-player"
	>
		<!-- Thin Interactive Top Progress Scrubber -->
		<div class="w-full h-1 bg-surface-inset relative group">
			<div
				class="h-full bg-accent transition-[width] duration-150"
				style="width: {audioStore.progressPercent}%"
			></div>
			<input
				type="range"
				min="0"
				max={Math.max(effectiveDuration, 1)}
				step="0.5"
				value={audioStore.currentTime}
				aria-label="Seek audio position"
				oninput={(e) => audioStore.seekTo(Number(e.currentTarget.value))}
				class="absolute inset-0 w-full h-3 -top-1 opacity-0 cursor-pointer"
			/>
		</div>

		<div class="max-w-[1600px] mx-auto px-3 sm:px-6 h-16 flex items-center justify-between gap-3">
			<!-- Left: Track Artwork & Info -->
			<div class="flex items-center gap-3 min-w-0 flex-1">
				<div class="w-10 h-10 rounded-xl bg-accent/15 border border-accent/35 flex items-center justify-center text-accent shrink-0 {audioStore.status === 'playing' ? 'animate-pulse' : ''}">
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 19V6l12-3v13M9 19c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zm12-3c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zM9 10l12-3" />
					</svg>
				</div>

				<div class="min-w-0 flex flex-col">
					<span class="text-xs sm:text-sm font-bold text-ink truncate" data-testid="audio-mini-title">
						{track.title}
					</span>
					<span class="text-[11px] text-ink-muted truncate">
						{track.artist || 'Unknown Artist'}{track.album ? ` · ${track.album}` : ''}
					</span>
					{#if audioStore.errorMessage}
						<span class="text-[10px] text-status-danger truncate">{audioStore.errorMessage}</span>
					{/if}
				</div>
			</div>

			<!-- Center: Transport Controls -->
			<div class="flex items-center gap-1.5 sm:gap-2.5 shrink-0">
				<button
					type="button"
					onclick={() => audioStore.playPrevious()}
					disabled={!audioStore.hasPrevious}
					aria-label="Previous track"
					class="p-2 rounded-lg text-ink-secondary hover:text-ink hover:bg-surface-elevated disabled:opacity-40 transition-colors"
				>
					<svg class="w-4 h-4" fill="currentColor" viewBox="0 0 24 24">
						<path d="M6 6h2v12H6zm3.5 6l8.5 6V6z" />
					</svg>
				</button>

				<button
					type="button"
					onclick={() => audioStore.togglePlayPause()}
					aria-label={audioStore.status === 'playing' ? 'Pause audio' : 'Play audio'}
					data-testid="audio-mini-toggle"
					class="w-9 h-9 rounded-full bg-accent text-accent-ink hover:bg-accent-hover flex items-center justify-center shadow-md transition-transform active:scale-95"
				>
					{#if audioStore.status === 'loading'}
						<div class="w-4 h-4 rounded-full border-2 border-accent-ink border-t-transparent animate-spin"></div>
					{:else if audioStore.status === 'playing'}
						<svg class="w-4 h-4" fill="currentColor" viewBox="0 0 24 24">
							<path d="M6 19h4V5H6v14zm8-14v14h4V5h-4z" />
						</svg>
					{:else}
						<svg class="w-4 h-4 ml-0.5" fill="currentColor" viewBox="0 0 24 24">
							<path d="M8 5v14l11-7z" />
						</svg>
					{/if}
				</button>

				<button
					type="button"
					onclick={() => audioStore.playNext()}
					disabled={!audioStore.hasNext}
					aria-label="Next track"
					class="p-2 rounded-lg text-ink-secondary hover:text-ink hover:bg-surface-elevated disabled:opacity-40 transition-colors"
				>
					<svg class="w-4 h-4" fill="currentColor" viewBox="0 0 24 24">
						<path d="M6 18l8.5-6L6 6v12zM16 6v12h2V6h-2z" />
					</svg>
				</button>
			</div>

			<!-- Right: Time, Repeat, Volume, Close -->
			<div class="hidden sm:flex items-center gap-3 flex-1 justify-end">
				<span class="text-[11px] font-mono text-ink-muted whitespace-nowrap">
					{mediaStore.formatDuration(Math.floor(audioStore.currentTime))} / {mediaStore.formatDuration(Math.floor(effectiveDuration))}
				</span>

				<button
					type="button"
					onclick={() => audioStore.cycleRepeatMode()}
					aria-label={`Repeat mode: ${audioStore.repeatMode}`}
					title={`Repeat: ${audioStore.repeatMode}`}
					class="px-2 py-1 rounded-lg border text-[10px] font-bold uppercase transition-colors {audioStore.repeatMode !== 'off'
						? 'border-accent/40 bg-accent/15 text-accent'
						: 'border-edge bg-surface-elevated text-ink-muted hover:text-ink'}"
				>
					{audioStore.repeatMode === 'one' ? '1x' : audioStore.repeatMode === 'all' ? 'All' : 'Rpt'}
				</button>

				<div class="flex items-center gap-1.5">
					<button
						type="button"
						onclick={() => audioStore.toggleMute()}
						aria-label={audioStore.isMuted ? 'Unmute audio' : 'Mute audio'}
						class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated"
					>
						{#if audioStore.isMuted || audioStore.volume === 0}
							<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5.586 15H4a1 1 0 01-1-1v-4a1 1 0 011-1h1.586l4.707-4.707C10.923 3.663 12 4.109 12 5v14c0 .891-1.077 1.337-1.707.707L5.586 15z M17 14l2-2m0 0l2-2m-2 2l-2-2m2 2l2 2" />
							</svg>
						{:else}
							<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15.536 8.464a5 5 0 010 7.072m2.828-9.9a9 9 0 010 12.728M5.586 15H4a1 1 0 01-1-1v-4a1 1 0 011-1h1.586l4.707-4.707C10.923 3.663 12 4.109 12 5v14c0 .891-1.077 1.337-1.707.707L5.586 15z" />
							</svg>
						{/if}
					</button>
					<input
						type="range"
						min="0"
						max="1"
						step="0.05"
						value={audioStore.isMuted ? 0 : audioStore.volume}
						aria-label="Audio volume"
						oninput={(e) => audioStore.setVolume(Number(e.currentTarget.value))}
						class="w-16 accent-[rgb(var(--umh-accent))]"
					/>
				</div>

				<button
					type="button"
					onclick={() => audioStore.stop()}
					aria-label="Close audio mini-player"
					data-testid="audio-mini-close"
					class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<!-- Mobile Close Button -->
			<button
				type="button"
				onclick={() => audioStore.stop()}
				aria-label="Close audio mini-player"
				class="sm:hidden p-1.5 rounded-lg text-ink-muted hover:text-ink"
			>
				<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
				</svg>
			</button>
		</div>
	</div>
{/if}
