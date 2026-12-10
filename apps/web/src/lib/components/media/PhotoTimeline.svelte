<script lang="ts">
	import { onMount } from 'svelte';
	import { mediaApi } from '../../api/media';
	import type { Photo } from '../../types/media';
	import {
		buildTimelineVirtualRows,
		sliceVisibleRows,
		type TimelineDayHeader
	} from '../../utils/photoTimelineLayout';

	interface Props {
		photos: Photo[];
		selectionMode?: boolean;
		selectedIds?: string[];
		onSelectPhoto: (photo: Photo) => void;
		onToggleSelect?: (photoId: string) => void;
	}

	let {
		photos,
		selectionMode = false,
		selectedIds = [],
		onSelectPhoto,
		onToggleSelect
	}: Props = $props();

	const selectedSet = $derived(new Set(selectedIds));

	let viewportEl = $state<HTMLDivElement | null>(null);
	let scrollTop = $state(0);
	let viewportHeight = $state(620);
	let viewportWidth = $state(960);

	const columns = $derived.by(() => {
		if (viewportWidth < 480) return 2;
		if (viewportWidth < 760) return 3;
		if (viewportWidth < 1040) return 4;
		return 5;
	});

	const rowHeight = $derived.by(() => {
		const usable = Math.max(280, viewportWidth - 72);
		return Math.max(150, Math.min(220, Math.floor(usable / columns)));
	});

	const layout = $derived(buildTimelineVirtualRows(photos, columns, rowHeight, 40));
	const visibleRows = $derived(sliceVisibleRows(layout.rows, scrollTop, viewportHeight, 320));

	const renderedTileCount = $derived.by(() =>
		visibleRows.reduce((acc, r) => acc + (r.kind === 'items' ? r.items.length : 0), 0)
	);

	// Group month scrubber entries for rapid jump navigation across large timelines
	const scrubberTicks = $derived.by(() => {
		const seen = new Set<string>();
		const ticks: TimelineDayHeader[] = [];
		for (const d of layout.dayStarts) {
			if (!seen.has(d.monthKey)) {
				seen.add(d.monthKey);
				ticks.push(d);
			}
		}
		return ticks.slice(0, 36);
	});

	const activeDayKey = $derived.by(() => {
		let current = layout.dayStarts[0]?.key ?? '';
		for (const d of layout.dayStarts) {
			if (d.top <= scrollTop + 56) current = d.key;
			else break;
		}
		return current;
	});

	function jumpToTop(topPx: number) {
		if (!viewportEl) return;
		viewportEl.scrollTo({ top: topPx, behavior: 'smooth' });
	}

	onMount(() => {
		if (!viewportEl) return;
		const measure = () => {
			if (!viewportEl) return;
			viewportWidth = viewportEl.clientWidth || 960;
			viewportHeight = viewportEl.clientHeight || 620;
		};
		measure();
		const ro = new ResizeObserver(measure);
		ro.observe(viewportEl);
		return () => ro.disconnect();
	});
</script>

<div class="relative flex gap-3 items-stretch" data-testid="photo-timeline-root">
	<div class="flex-1 min-w-0 flex flex-col gap-2">
		<div
			class="flex flex-wrap items-center justify-between gap-2 px-3 py-2 rounded-xl bg-surface-elevated border border-edge text-xs text-ink-muted"
			data-testid="photo-timeline-stats"
		>
			<span class="font-medium text-ink">
				{photos.length.toLocaleString()} photos across {layout.dayStarts.length} day{layout.dayStarts.length === 1 ? '' : 's'}
			</span>
			<span>
				Virtualized DOM: <strong class="text-accent">{renderedTileCount}</strong> active tiles · WebP 320px pyramid
			</span>
		</div>

		<div
			bind:this={viewportEl}
			onscroll={(e) => {
				scrollTop = e.currentTarget.scrollTop;
			}}
			class="relative h-[66vh] min-h-[400px] overflow-y-auto rounded-2xl border border-edge bg-surface/50 px-3 py-2 scroll-smooth"
			data-testid="photo-timeline-viewport"
		>
			<div class="relative w-full" style="height: {layout.totalHeight}px;">
				{#each visibleRows as row (row.id)}
					{#if row.kind === 'header'}
						<div
							class="absolute left-0 right-0 flex items-center justify-between px-2 border-b border-edge/60 bg-surface/90 backdrop-blur-sm z-10 rounded-md"
							style="transform: translateY({row.top}px); height: {row.height - 4}px;"
							data-testid="photo-timeline-day-header"
						>
							<span class="text-sm font-semibold text-ink">{row.label}</span>
							<span class="text-[11px] text-ink-muted">{row.count} photo{row.count === 1 ? '' : 's'}</span>
						</div>
					{:else}
						<div
							class="absolute left-0 right-0 grid gap-2.5 py-1"
							style="transform: translateY({row.top}px); height: {row.height}px; grid-template-columns: repeat({columns}, minmax(0, 1fr));"
						>
							{#each row.items as photo (photo.id)}
								{@const isSelected = selectedSet.has(photo.id)}
								<div
									data-testid="photo-timeline-tile"
									class="group relative w-full h-full rounded-xl overflow-hidden bg-surface-inset transition-all {isSelected
										? 'border-2 border-accent ring-2 ring-accent/50'
										: 'border border-edge hover:border-accent/70'}"
								>
									<button
										type="button"
										onclick={() => (selectionMode && onToggleSelect ? onToggleSelect(photo.id) : onSelectPhoto(photo))}
										class="w-full h-full text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent"
										aria-label="Preview {photo.title}"
									>
										<img
											src={mediaApi.getPhotoThumbnailUrl(photo.id, 320)}
											alt={photo.title}
											loading="lazy"
											decoding="async"
											onerror={(e) => {
												const img = e.currentTarget as HTMLImageElement;
												if (!img.dataset.fallbackApplied) {
													img.dataset.fallbackApplied = '1';
													img.src = mediaApi.getPhotoUrl(photo.id);
												}
											}}
											class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300 {isSelected ? 'scale-[0.94] rounded-lg' : ''}"
										/>
									</button>
									{#if onToggleSelect}
										<button
											type="button"
											onclick={(e) => {
												e.stopPropagation();
												onToggleSelect(photo.id);
											}}
											data-testid="photo-select-checkbox"
											aria-label="{isSelected ? 'Deselect' : 'Select'} {photo.title}"
											aria-pressed={isSelected}
											class="absolute top-1.5 left-1.5 z-10 w-6 h-6 rounded-full border flex items-center justify-center text-xs font-bold transition-all {isSelected
												? 'bg-accent text-accent-ink border-white shadow'
												: selectionMode
													? 'bg-black/65 text-white border-white/70'
													: 'bg-black/55 text-white/90 border-white/50 opacity-0 group-hover:opacity-100 focus:opacity-100'}"
										>
											{#if isSelected}✓{/if}
										</button>
									{/if}
									{#if photo.has_gps || (photo.gps_latitude != null && photo.gps_longitude != null)}
										<span
											class="absolute top-1.5 right-1.5 px-1.5 py-0.5 rounded-full bg-black/70 text-[10px] font-medium text-emerald-300 border border-emerald-400/40 pointer-events-none"
											title="Geotagged photo"
										>
											GPS
										</span>
									{/if}
									<div
										class="absolute inset-x-0 bottom-0 p-2 bg-gradient-to-t from-black/85 via-black/45 to-transparent opacity-0 group-hover:opacity-100 transition-opacity pointer-events-none"
									>
										<div class="text-[11px] font-semibold text-white truncate">{photo.title}</div>
										<div class="text-[10px] text-white/75 truncate">
											{#if photo.camera_model}{photo.camera_model}{/if}
											{#if photo.f_number} · f/{photo.f_number.toFixed(1)}{/if}
											{#if photo.iso} · ISO {photo.iso}{/if}
										</div>
									</div>
								</div>
							{/each}
						</div>
					{/if}
				{/each}
			</div>
		</div>
	</div>

	{#if scrubberTicks.length > 0}
		<nav
			aria-label="Timeline date scrubber"
			data-testid="photo-date-scrubber"
			class="hidden sm:flex flex-col gap-1 w-24 shrink-0 max-h-[66vh] overflow-y-auto rounded-2xl border border-edge bg-surface-elevated/90 p-2"
		>
			<div class="text-[10px] uppercase tracking-wider font-semibold text-ink-muted px-1 pb-1 border-b border-edge">
				Jump Date
			</div>
			{#each scrubberTicks as tick (tick.monthKey)}
				<button
					type="button"
					onclick={() => jumpToTop(tick.top)}
					class="px-2 py-1 rounded-lg text-[11px] text-left font-medium transition-colors truncate {activeDayKey.startsWith(tick.monthKey)
						? 'bg-accent text-accent-ink'
						: 'text-ink-muted hover:text-ink hover:bg-surface-inset'}"
					title="Jump to {tick.monthKey}"
				>
					{tick.monthKey}
				</button>
			{/each}
		</nav>
	{/if}
</div>
