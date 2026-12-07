<script lang="ts">
	interface Props {
		title: string;
		subtitle?: string;
		posterPath?: string | null;
		aspectClass?: string;
		resolutionBadge?: string;
		progressRatio?: number;
		isCompleted?: boolean;
		communityRating?: number | null;
		onPlay?: () => void;
		onClick?: () => void;
	}

	let {
		title,
		subtitle = '',
		posterPath = null,
		aspectClass = 'aspect-[2/3]',
		resolutionBadge = '',
		progressRatio = 0,
		isCompleted = false,
		communityRating = null,
		onPlay,
		onClick
	}: Props = $props();

	let imageFailed = $state(false);

	$effect(() => {
		if (posterPath !== undefined) {
			imageFailed = false;
		}
	});

	function handleKeydown(e: KeyboardEvent) {
		if (e.key === 'Enter' || e.key === ' ') {
			e.preventDefault();
			if (onClick) onClick();
		}
	}
</script>

<div
	class="group relative flex flex-col rounded-xl overflow-hidden bg-surface border border-edge hover:border-accent/60 hover:shadow-xl transition-all duration-300 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent cursor-pointer"
	role="button"
	tabindex="0"
	onclick={onClick}
	onkeydown={handleKeydown}
	aria-label="{title}{subtitle ? ` - ${subtitle}` : ''}"
>
	<!-- Poster Artwork Container -->
	<div class="relative w-full {aspectClass} bg-surface-inset overflow-hidden">
		{#if posterPath && !imageFailed}
			<img
				src={posterPath}
				alt={title}
				class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-500"
				loading="lazy"
				onerror={() => { imageFailed = true; }}
			/>
		{:else}
			<div class="w-full h-full flex flex-col items-center justify-center p-4 text-ink-muted bg-surface-elevated">
				<svg class="w-12 h-12 mb-2 opacity-50" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M7 4v16M17 4v16M3 8h4m10 0h4M3 12h18M3 16h4m10 0h4M4 20h16a1 1 0 001-1V5a1 1 0 00-1-1H4a1 1 0 00-1 1v14a1 1 0 001 1z" />
				</svg>
				<span class="text-xs text-center text-ink-muted font-medium line-clamp-2">{title}</span>
			</div>
		{/if}

		<!-- Subtle Vignette / Gradient -->
		<div class="absolute inset-0 bg-gradient-to-t from-slate-950/80 via-transparent to-black/20 pointer-events-none"></div>

		<!-- Resolution / HDR Pill Badge -->
		{#if resolutionBadge}
			<div class="absolute top-2 left-2 px-1.5 py-0.5 rounded text-[10px] font-bold tracking-wider uppercase bg-black/70 backdrop-blur-md text-blue-400 border border-blue-500/30">
				{resolutionBadge}
			</div>
		{/if}

		<!-- Community Rating Badge -->
		{#if communityRating != null && communityRating > 0}
			<div class="absolute top-2 right-2 flex items-center space-x-1 px-1.5 py-0.5 rounded text-[10px] font-bold bg-black/70 backdrop-blur-md text-amber-400 border border-amber-500/30">
				<svg class="w-3 h-3 fill-amber-400" viewBox="0 0 20 20">
					<path d="M9.049 2.927c.3-.921 1.603-.921 1.902 0l1.07 3.292a1 1 0 00.95.69h3.462c.969 0 1.371 1.24.588 1.81l-2.8 2.034a1 1 0 00-.364 1.118l1.07 3.292c.3.921-.755 1.688-1.54 1.118l-2.8-2.034a1 1 0 00-1.175 0l-2.8 2.034c-.784.57-1.838-.197-1.539-1.118l1.07-3.292a1 1 0 00-.364-1.118L2.98 8.72c-.783-.57-.38-1.81.588-1.81h3.461a1 1 0 00.951-.69l1.07-3.292z" />
				</svg>
				<span>{communityRating.toFixed(1)}</span>
			</div>
		{/if}

		<!-- Completed Checkmark Badge -->
		{#if isCompleted}
			<div class="absolute top-2 right-2 w-6 h-6 rounded-full flex items-center justify-center bg-emerald-500/90 text-white shadow-lg shadow-emerald-500/30">
				<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2.5" d="M5 13l4 4L19 7" />
				</svg>
			</div>
		{/if}

		<!-- Play Button Hover / Focus Overlay -->
		<div class="absolute inset-0 flex items-center justify-center bg-black/40 opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity duration-300">
			<button
				type="button"
				class="w-12 h-12 rounded-full flex items-center justify-center bg-blue-600 hover:bg-blue-500 text-white shadow-lg shadow-blue-600/40 transform scale-90 group-hover:scale-100 transition-transform duration-200 focus:outline-none focus:ring-2 focus:ring-white"
				onclick={(e) => {
					e.stopPropagation();
					if (onPlay) onPlay();
					else if (onClick) onClick();
				}}
				aria-label="Play {title}"
			>
				<svg class="w-6 h-6 ml-0.5 fill-current" viewBox="0 0 24 24">
					<path d="M8 5v14l11-7z" />
				</svg>
			</button>
		</div>

		<!-- Watch Progress Bar -->
		{#if progressRatio > 0 && !isCompleted}
			<div class="absolute bottom-0 inset-x-0 h-1.5 bg-slate-800/80">
				<div
					class="h-full bg-blue-500 transition-all duration-300"
					style="width: {Math.min(Math.round(progressRatio * 100), 100)}%"
				></div>
			</div>
		{/if}
	</div>

	<!-- Metadata Footer -->
	<div class="p-3 flex flex-col justify-between flex-1">
		<h3 class="text-sm font-semibold text-ink line-clamp-1 group-hover:text-accent transition-colors">
			{title}
		</h3>
		{#if subtitle}
			<p class="text-xs text-ink-muted mt-1 line-clamp-1">
				{subtitle}
			</p>
		{/if}
	</div>
</div>
