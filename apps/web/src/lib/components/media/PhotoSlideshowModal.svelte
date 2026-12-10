<script lang="ts">
	import { onDestroy } from 'svelte';
	import { mediaApi } from '../../api/media';
	import type { Photo } from '../../types/media';
	import { focusTrap } from '../../actions/focusTrap';

	interface Props {
		photos: Photo[];
		startIndex?: number;
		onClose: () => void;
	}

	let { photos, startIndex = 0, onClose }: Props = $props();

	let currentIndex = $state(0);
	let isPlaying = $state(true);
	let intervalSec = $state<number>(5);
	let transitionStyle = $state<'fade' | 'zoom' | 'slide'>('fade');
	let shuffle = $state(false);
	let modalRootEl = $state<HTMLDivElement | null>(null);
	let slideKey = $state(0);

	$effect(() => {
		currentIndex = Math.max(0, Math.min(startIndex, Math.max(0, photos.length - 1)));
	});

	const currentPhoto = $derived(photos[currentIndex] ?? null);

	function stepNext() {
		if (photos.length <= 1) return;
		if (shuffle) {
			let next = Math.floor(Math.random() * photos.length);
			if (next === currentIndex) next = (currentIndex + 1) % photos.length;
			currentIndex = next;
		} else {
			currentIndex = (currentIndex + 1) % photos.length;
		}
		slideKey += 1;
	}

	function stepPrev() {
		if (photos.length <= 1) return;
		currentIndex = (currentIndex - 1 + photos.length) % photos.length;
		slideKey += 1;
	}

	async function toggleFullscreen() {
		if (!modalRootEl) return;
		try {
			if (!document.fullscreenElement) {
				await modalRootEl.requestFullscreen();
			} else {
				await document.exitFullscreen();
			}
		} catch {
			// Fullscreen may be declined in headless/iframe environments
		}
	}

	let timer: ReturnType<typeof setInterval> | null = null;
	$effect(() => {
		if (timer) {
			clearInterval(timer);
			timer = null;
		}
		if (isPlaying && photos.length > 1) {
			timer = setInterval(() => {
				stepNext();
			}, intervalSec * 1000);
		}
		return () => {
			if (timer) {
				clearInterval(timer);
				timer = null;
			}
		};
	});

	onDestroy(() => {
		if (timer) clearInterval(timer);
		if (typeof document !== 'undefined' && document.fullscreenElement) {
			void document.exitFullscreen().catch(() => {});
		}
	});

	function handleKeydown(e: KeyboardEvent) {
		if (e.key === 'Escape') {
			e.preventDefault();
			onClose();
		} else if (e.key === 'ArrowRight') {
			e.preventDefault();
			stepNext();
		} else if (e.key === 'ArrowLeft') {
			e.preventDefault();
			stepPrev();
		} else if (e.key === ' ') {
			e.preventDefault();
			isPlaying = !isPlaying;
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

{#if currentPhoto}
	<div
		bind:this={modalRootEl}
		use:focusTrap={{ onClose }}
		role="dialog"
		aria-modal="true"
		aria-label="Fullscreen Photo Slideshow"
		data-testid="photo-slideshow-modal"
		class="fixed inset-0 z-50 bg-black flex flex-col justify-between select-none"
	>
		<!-- Top control bar -->
		<div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3 bg-gradient-to-b from-black/85 to-transparent z-20 text-white text-xs">
			<div class="min-w-0">
				<div class="text-sm font-bold truncate" data-testid="slideshow-photo-title">
					{currentPhoto.title}
				</div>
				<div class="text-[11px] text-white/75 flex flex-wrap gap-2">
					<span>{currentIndex + 1} / {photos.length}</span>
					{#if currentPhoto.date_taken}
						<span>• {currentPhoto.date_taken.slice(0, 10)}</span>
					{/if}
					{#if currentPhoto.camera_make || currentPhoto.camera_model}
						<span>• {[currentPhoto.camera_make, currentPhoto.camera_model].filter(Boolean).join(' ')}</span>
					{/if}
				</div>
			</div>

			<div class="flex flex-wrap items-center gap-2">
				<label class="flex items-center gap-1.5 bg-white/10 rounded-lg px-2 py-1">
					<span class="text-white/75">Interval</span>
					<select
						bind:value={intervalSec}
						aria-label="Slideshow interval seconds"
						class="bg-transparent text-white font-semibold focus:outline-none"
					>
						<option class="text-black" value={3}>3s</option>
						<option class="text-black" value={5}>5s</option>
						<option class="text-black" value={10}>10s</option>
						<option class="text-black" value={20}>20s</option>
					</select>
				</label>

				<label class="flex items-center gap-1.5 bg-white/10 rounded-lg px-2 py-1">
					<span class="text-white/75">Transition</span>
					<select
						bind:value={transitionStyle}
						aria-label="Slideshow transition effect"
						class="bg-transparent text-white font-semibold focus:outline-none"
					>
						<option class="text-black" value="fade">Fade</option>
						<option class="text-black" value="zoom">Zoom</option>
						<option class="text-black" value="slide">Slide</option>
					</select>
				</label>

				<button
					type="button"
					onclick={() => (shuffle = !shuffle)}
					aria-pressed={shuffle}
					class="px-2.5 py-1 rounded-lg border transition-colors {shuffle
						? 'bg-accent text-accent-ink border-accent'
						: 'bg-white/10 text-white border-white/20 hover:bg-white/20'}"
				>
					Shuffle
				</button>

				<button
					type="button"
					onclick={toggleFullscreen}
					class="px-2.5 py-1 rounded-lg bg-white/10 border border-white/20 hover:bg-white/20"
				>
					Fullscreen
				</button>

				<button
					type="button"
					onclick={onClose}
					data-testid="slideshow-close-btn"
					class="px-3 py-1 rounded-lg bg-red-600/80 hover:bg-red-600 text-white font-semibold"
				>
					Exit
				</button>
			</div>
		</div>

		<!-- Stage canvas -->
		<div class="relative flex-1 flex items-center justify-center overflow-hidden px-12 py-4">
			{#key `${currentPhoto.id}-${slideKey}`}
				<img
					src={mediaApi.getPhotoThumbnailUrl(currentPhoto.id, 1080)}
					alt={currentPhoto.title}
					onerror={(e) => {
						const img = e.currentTarget as HTMLImageElement;
						if (!img.dataset.fallbackApplied) {
							img.dataset.fallbackApplied = '1';
							img.src = mediaApi.getPhotoUrl(currentPhoto.id);
						}
					}}
					class="max-w-full max-h-[80dvh] object-contain rounded-lg shadow-2xl {transitionStyle === 'zoom'
						? 'animate-[pulse_0.45s_ease-out_1]'
						: transitionStyle === 'slide'
							? 'transition-transform duration-300'
							: 'animate-fade-in'}"
				/>
			{/key}

			<button
				type="button"
				onclick={stepPrev}
				data-testid="slideshow-prev-btn"
				aria-label="Previous slide"
				class="absolute left-3 top-1/2 -translate-y-1/2 w-10 h-10 rounded-full bg-black/60 hover:bg-black/85 text-white border border-white/20 flex items-center justify-center text-lg"
			>
				‹
			</button>
			<button
				type="button"
				onclick={stepNext}
				data-testid="slideshow-next-btn"
				aria-label="Next slide"
				class="absolute right-3 top-1/2 -translate-y-1/2 w-10 h-10 rounded-full bg-black/60 hover:bg-black/85 text-white border border-white/20 flex items-center justify-center text-lg"
			>
				›
			</button>
		</div>

		<!-- Bottom transport bar -->
		<div class="flex items-center justify-center gap-4 px-4 py-3 bg-gradient-to-t from-black/85 to-transparent z-20">
			<button
				type="button"
				onclick={stepPrev}
				class="px-3 py-1.5 rounded-lg bg-white/10 hover:bg-white/20 text-white text-xs font-medium"
			>
				Previous
			</button>
			<button
				type="button"
				onclick={() => (isPlaying = !isPlaying)}
				data-testid="slideshow-play-pause-btn"
				class="px-5 py-1.5 rounded-lg bg-accent text-accent-ink text-xs font-bold shadow"
			>
				{isPlaying ? 'Pause' : 'Resume'}
			</button>
			<button
				type="button"
				onclick={stepNext}
				class="px-3 py-1.5 rounded-lg bg-white/10 hover:bg-white/20 text-white text-xs font-medium"
			>
				Next
			</button>
		</div>
	</div>
{/if}
