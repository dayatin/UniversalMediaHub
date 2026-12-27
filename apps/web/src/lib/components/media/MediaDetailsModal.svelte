<script lang="ts">
	import { mediaStore } from '../../stores/media.svelte';
	import { mediaApi } from '../../api/media';
	import { castStore } from '../../stores/casting.svelte';
	import Button from '../Button.svelte';
	import Badge from '../Badge.svelte';
	import AddToCollectionPlaylistModal from './AddToCollectionPlaylistModal.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';

	interface Props {
		onPlayMedia?: (mediaId: string, versionId?: string, title?: string, subtitle?: string) => void;
	}

	let { onPlayMedia }: Props = $props();
	let activeSeasonIndex = $state(0);
	let newTagInput = $state('');

	$effect(() => {
		if (mediaStore.selectedSeries) {
			activeSeasonIndex = 0;
		}
		newTagInput = '';
	});

	async function submitTag(mediaId: string) {
		const trimmed = newTagInput.trim();
		if (!trimmed) return;
		newTagInput = '';
		await mediaStore.addTag(mediaId, trimmed);
	}

	function formatTrackLang(lang?: string | null): string {
		return (lang && lang.trim()) ? lang.toUpperCase() : 'UND';
	}

	function handleKeydown(e: KeyboardEvent) {
		if (e.key === 'Escape') {
			if (mediaStore.selectedMovie) mediaStore.selectMovie(null);
			else if (mediaStore.selectedSeries) mediaStore.selectSeries(null);
			else if (mediaStore.selectedPhoto) mediaStore.selectPhoto(null);
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

<!-- Rich Movie Details Modal -->
{#if mediaStore.selectedMovie}
	{@const m = mediaStore.selectedMovie}
	{@const primaryVer = m.versions[0]}
	{@const isFav = mediaStore.isFavorite(m.id)}
	{@const prog = mediaStore.getProgressRatio(m.id)}
	{@const backdropUrl = mediaStore.resolveBackdropUrl('movie', m.id, m.backdrop_path, m.poster_path)}
	{@const itemTags = mediaStore.itemTagsMap[m.id] ?? []}

	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-5 bg-black/85 animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-labelledby="movie-details-title"
		use:focusTrap={{ onClose: () => mediaStore.selectMovie(null) }}
	>
		<div class="relative w-full max-w-3xl bg-surface border border-edge rounded-2xl shadow-2xl overflow-hidden max-h-[92dvh] flex flex-col">
			<!-- Cinematic Backdrop Banner -->
			<div class="relative h-48 sm:h-64 bg-surface-inset shrink-0 overflow-hidden">
				<img
					src={backdropUrl}
					alt={m.title}
					class="w-full h-full object-cover object-center opacity-70"
				/>
				<div class="absolute inset-0 bg-gradient-to-t from-surface via-surface/65 to-black/30"></div>

				<button
					type="button"
					class="absolute top-3 right-3 text-white bg-black/60 hover:bg-black/80 p-2 rounded-full transition-colors"
					onclick={() => mediaStore.selectMovie(null)}
					aria-label="Close movie details"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>

				<div class="absolute bottom-4 inset-x-4 sm:inset-x-6 flex flex-col gap-2">
					<div class="flex flex-wrap items-center gap-2">
						{#if mediaStore.getResolutionBadge(m.versions)}
							<Badge variant="info" size="sm">{mediaStore.getResolutionBadge(m.versions)}</Badge>
						{/if}
						{#if m.content_rating && m.content_rating !== 'NotRated'}
							<Badge variant="neutral" size="sm">{m.content_rating}</Badge>
						{/if}
						{#if m.release_year}
							<span class="text-xs font-medium text-ink-secondary">{m.release_year}</span>
						{/if}
						{#if m.duration_secs}
							<span class="text-xs font-medium text-ink-secondary">• {mediaStore.formatDuration(m.duration_secs)}</span>
						{/if}
						{#if m.community_rating}
							<span class="text-xs font-bold text-amber-400">★ {m.community_rating.toFixed(1)}</span>
						{/if}
					</div>
					<h2 id="movie-details-title" class="text-2xl sm:text-3xl font-extrabold text-ink tracking-tight leading-tight">
						{m.title}
					</h2>
				</div>
			</div>

			<!-- Scrollable Body -->
			<div class="p-4 sm:p-6 space-y-5 overflow-y-auto flex-1">
				<!-- Primary Action Strip -->
				<div class="flex flex-wrap items-center gap-2.5">
					<Button
						variant="primary"
						size="md"
						onclick={() => {
							const id = m.id;
							const ver = primaryVer?.version_id;
							const title = m.title;
							const sub = m.release_year ? `${m.release_year}` : 'Movie';
							mediaStore.selectMovie(null);
							onPlayMedia?.(id, ver, title, sub);
						}}
					>
						<svg class="w-4 h-4 mr-2 fill-current" viewBox="0 0 24 24">
							<path d="M8 5v14l11-7z" />
						</svg>
						{prog > 0 && !mediaStore.isCompleted(m.id) ? `Resume (${Math.round(prog * 100)}%)` : 'Play Movie'}
					</Button>

					<Button
						variant={isFav ? 'primary' : 'secondary'}
						size="md"
						onclick={() => { void mediaStore.toggleFavorite(m.id); }}
					>
						<svg class="w-4 h-4 mr-1.5 {isFav ? 'fill-current' : ''}" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4.318 6.318a4.5 4.5 0 000 6.364L12 20.364l7.682-7.682a4.5 4.5 0 00-6.364-6.364L12 7.636l-1.318-1.318a4.5 4.5 0 00-6.364 0z" />
						</svg>
						{isFav ? 'Favorited' : 'Add to My List'}
					</Button>

					<Button
						variant="secondary"
						size="md"
						onclick={() => mediaStore.openAddToListModal(m.id, 'movie', m.title)}
					>
						+ Playlist / Collection
					</Button>

					<Button
						variant="secondary"
						size="md"
						onclick={() => {
							if (castStore.selectedTarget) {
								void castStore.handoverPlayback({
									target_id: castStore.selectedTarget.id,
									media_id: m.id,
									version_id: primaryVer?.version_id,
									title: m.title,
									subtitle: m.release_year ? `${m.release_year}` : 'Movie',
									duration_secs: m.duration_secs
								});
							} else {
								castStore.openPicker(true);
							}
						}}
					>
						Cast
					</Button>

					{#if mediaStore.isCompleted(m.id)}
						<Button variant="ghost" size="sm" onclick={() => { void mediaStore.markUnplayed(m.id); }}>
							Mark Unplayed
						</Button>
					{:else}
						<Button variant="ghost" size="sm" onclick={() => { void mediaStore.markPlayed(m.id, m.duration_secs); }}>
							Mark Played
						</Button>
					{/if}
				</div>

				{#if m.tagline}
					<p class="text-xs sm:text-sm text-accent italic font-medium">"{m.tagline}"</p>
				{/if}

				{#if m.overview}
					<p class="text-sm text-ink-secondary leading-relaxed">{m.overview}</p>
				{/if}

				{#if (m.genres && m.genres.length > 0) || (m.directors && m.directors.length > 0)}
					<div class="flex flex-wrap items-center gap-2">
						{#each m.genres || [] as g}
							<span class="px-2.5 py-0.5 rounded-full text-xs bg-surface-elevated text-ink-secondary border border-edge font-medium">{mediaStore.normalizeGenreLabel(g)}</span>
						{/each}
						{#if m.directors && m.directors.length > 0}
							<span class="text-xs text-ink-muted ml-auto">Directed by <strong class="text-ink">{m.directors.join(', ')}</strong></span>
						{/if}
					</div>
				{/if}

				<!-- Personal Tags & Optional Metadata Enrichment -->
				<div class="p-3 rounded-xl bg-surface-inset border border-edge space-y-2.5">
					<div class="flex items-center justify-between gap-2">
						<h3 class="text-xs font-semibold text-ink-muted uppercase tracking-wider">Custom Tags</h3>
						<Button variant="ghost" size="sm" onclick={() => { void mediaStore.enrichMetadata(m.id); }}>
							Refresh Metadata
						</Button>
					</div>
					<div class="flex flex-wrap items-center gap-1.5">
						{#each itemTags as t}
							<span class="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-xs bg-accent/15 text-accent border border-accent/30 font-medium">
								#{t}
								<button
									type="button"
									class="hover:text-ink ml-0.5"
									aria-label="Remove tag {t}"
									onclick={() => { void mediaStore.removeTag(m.id, t); }}
								>×</button>
							</span>
						{/each}
						<form
							class="inline-flex items-center gap-1.5"
							onsubmit={(e) => { e.preventDefault(); void submitTag(m.id); }}
						>
							<input
								type="text"
								aria-label="Add custom tag"
								bind:value={newTagInput}
								placeholder="Add tag..."
								maxlength="32"
								class="px-2.5 py-1 bg-surface border border-edge rounded-lg text-xs text-ink placeholder-ink-muted focus:outline-none focus:border-accent w-32"
							/>
							<Button type="submit" variant="secondary" size="sm">Add</Button>
						</form>
					</div>
				</div>

				{#if m.cast && m.cast.length > 0}
					<div class="space-y-2">
						<h3 class="text-xs font-semibold text-ink-muted uppercase tracking-wider">Cast</h3>
						<div class="flex flex-wrap gap-2">
							{#each m.cast.slice(0, 8) as member}
								<div class="px-2.5 py-1.5 rounded-lg bg-surface-inset border border-edge text-xs">
									<span class="font-semibold text-ink">{member.name}</span>
									{#if member.character}
										<span class="text-ink-muted"> as {member.character}</span>
									{/if}
								</div>
							{/each}
						</div>
					</div>
				{/if}

				<!-- Media Versions, Codec, Audio & Subtitle Stream Badges -->
				{#if m.versions && m.versions.length > 0}
					<div class="space-y-2.5">
						<h3 class="text-xs font-semibold text-ink-muted uppercase tracking-wider">Video Versions &amp; Streams</h3>
						<div class="space-y-2">
							{#each m.versions as v}
								<div class="p-3 rounded-xl bg-surface-inset border border-edge space-y-2">
									<div class="flex flex-wrap items-center justify-between gap-2">
										<div class="flex flex-wrap items-center gap-2 text-xs">
											<Badge variant="info" size="sm">{mediaStore.normalizeResolutionLabel(v.resolution)}</Badge>
											{#if v.width > 0 && v.height > 0}
												<span class="font-mono text-ink-muted">{v.width}x{v.height}</span>
											{/if}
											<span class="font-mono font-semibold text-ink">{v.video_codec.toUpperCase()}</span>
											{#if v.frame_rate > 0}
												<span class="text-ink-muted">{v.frame_rate.toFixed(0)} fps</span>
											{/if}
											{#if v.hdr && v.hdr !== 'Sdr' && v.hdr !== 'None'}
												<Badge variant="warning" size="sm">{v.hdr}</Badge>
											{/if}
											{#if v.bitrate_kbps > 0}
												<span class="text-ink-muted">({(v.bitrate_kbps / 1000).toFixed(1)} Mbps)</span>
											{/if}
											{#if v.edition}
												<Badge variant="neutral" size="sm">{v.edition}</Badge>
											{/if}
										</div>
										<Button
											variant="primary"
											size="sm"
											onclick={() => {
												const id = m.id;
												const ver = v.version_id;
												const title = m.title;
												const sub = `${v.resolution} ${v.video_codec}`;
												mediaStore.selectMovie(null);
												onPlayMedia?.(id, ver, title, sub);
											}}
										>
											Play Version
										</Button>
									</div>

									{#if v.file_id || m.file_id}
										<div class="text-[11px] font-mono text-ink-secondary break-all bg-surface/60 px-2.5 py-1.5 rounded-lg border border-edge/60">
											<span class="text-ink-muted">File:</span> {mediaStore.getFileBasename(v.file_id || m.file_id)}
										</div>
									{/if}

									{#if (v.audio_streams?.length ?? 0) > 0 || (v.subtitle_streams?.length ?? 0) > 0}
										<div class="flex flex-wrap gap-1.5 pt-1 border-t border-edge/60 text-[11px]">
											{#each v.audio_streams || [] as aud}
												<span class="px-2 py-0.5 rounded bg-surface-elevated border border-edge text-ink-secondary">
													Audio: {formatTrackLang(aud.language)} • {aud.codec} {aud.channels}
												</span>
											{/each}
											{#each v.subtitle_streams || [] as sub}
												<span class="px-2 py-0.5 rounded bg-surface-elevated border border-edge text-ink-secondary">
													CC: {formatTrackLang(sub.language)} ({sub.codec}){sub.is_external ? ' · Ext' : ''}
												</span>
											{/each}
										</div>
									{/if}
								</div>
							{/each}
						</div>
					</div>
				{/if}
			</div>
		</div>
	</div>
{/if}

<!-- Rich Series & Seasons Detail Modal -->
{#if mediaStore.selectedSeries}
	{@const s = mediaStore.selectedSeries}
	{@const sortedSeasons = [...(s.seasons ?? [])].sort((a, b) => a.season_number - b.season_number)}
	{@const currentSeason = sortedSeasons[activeSeasonIndex] ?? sortedSeasons[0]}
	{@const firstEp = currentSeason?.episodes?.[0] ?? sortedSeasons[0]?.episodes?.[0]}
	{@const isFav = mediaStore.isFavorite(s.id)}
	{@const seriesArtwork = mediaStore.resolveBackdropUrl('series', s.id, s.backdrop_path, s.poster_path, firstEp?.id)}
	{@const seriesTags = mediaStore.itemTagsMap[s.id] ?? []}

	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-5 bg-black/85 animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-labelledby="series-details-title"
		use:focusTrap={{ onClose: () => mediaStore.selectSeries(null) }}
	>
		<div class="relative w-full max-w-3xl bg-surface border border-edge rounded-2xl shadow-2xl overflow-hidden max-h-[92dvh] flex flex-col">
			<!-- Cinematic Backdrop Header -->
			<div class="relative h-44 sm:h-56 bg-surface-inset shrink-0 overflow-hidden">
				<img
					src={seriesArtwork}
					alt={s.title}
					class="w-full h-full object-cover object-center opacity-65"
				/>
				<div class="absolute inset-0 bg-gradient-to-t from-surface via-surface/70 to-black/30"></div>

				<button
					type="button"
					class="absolute top-3 right-3 text-white bg-black/60 hover:bg-black/80 p-2 rounded-full transition-colors"
					onclick={() => mediaStore.selectSeries(null)}
					aria-label="Close series details"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>

				<div class="absolute bottom-4 inset-x-4 sm:inset-x-6 flex flex-col gap-1.5">
					<div class="flex flex-wrap items-center gap-2 text-xs">
						{#if s.status}<Badge variant="info" size="sm">{s.status}</Badge>{/if}
						{#if s.content_rating && s.content_rating !== 'NotRated'}<Badge variant="neutral" size="sm">{s.content_rating}</Badge>{/if}
						{#if s.first_aired_year}<span class="text-ink-secondary font-medium">{s.first_aired_year}</span>{/if}
						{#if s.network}<span class="text-ink-secondary font-medium">• {s.network}</span>{/if}
						{#if s.community_rating}<span class="font-bold text-amber-400">★ {s.community_rating.toFixed(1)}</span>{/if}
					</div>
					<h2 id="series-details-title" class="text-2xl sm:text-3xl font-extrabold text-ink tracking-tight">
						{s.title}
					</h2>
				</div>
			</div>

			<div class="p-4 sm:p-6 space-y-5 overflow-y-auto flex-1">
				<!-- Actions Bar -->
				<div class="flex flex-wrap items-center gap-2.5">
					{#if firstEp}
						<Button
							variant="primary"
							size="md"
							onclick={() => {
								const id = firstEp.id;
								const ver = firstEp.versions[0]?.version_id;
								const title = `${s.title} — ${firstEp.title}`;
								const sub = `Season ${firstEp.season_number} • Episode ${firstEp.episode_number}`;
								mediaStore.selectSeries(null);
								onPlayMedia?.(id, ver, title, sub);
							}}
						>
							<svg class="w-4 h-4 mr-2 fill-current" viewBox="0 0 24 24">
								<path d="M8 5v14l11-7z" />
							</svg>
							Play S{firstEp.season_number}·E{firstEp.episode_number}
						</Button>
					{/if}

					<Button
						variant={isFav ? 'primary' : 'secondary'}
						size="md"
						onclick={() => { void mediaStore.toggleFavorite(s.id); }}
					>
						<svg class="w-4 h-4 mr-1.5 {isFav ? 'fill-current' : ''}" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4.318 6.318a4.5 4.5 0 000 6.364L12 20.364l7.682-7.682a4.5 4.5 0 00-6.364-6.364L12 7.636l-1.318-1.318a4.5 4.5 0 00-6.364 0z" />
						</svg>
						{isFav ? 'Favorited' : 'Add to My List'}
					</Button>
					<Button
						variant="ghost"
						size="sm"
						onclick={() => mediaStore.openAddToListModal(s.id, 'series', s.title)}
					>
						+ Playlist / Collection
					</Button>
					<Button variant="ghost" size="sm" onclick={() => { void mediaStore.enrichMetadata(s.id); }}>
						Refresh Metadata
					</Button>
				</div>

				<!-- Personal Series Tags -->
				<div class="flex flex-wrap items-center gap-1.5">
					{#each seriesTags as t}
						<span class="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-xs bg-accent/15 text-accent border border-accent/30 font-medium">
							#{t}
							<button
								type="button"
								class="hover:text-ink ml-0.5"
								aria-label="Remove tag {t}"
								onclick={() => { void mediaStore.removeTag(s.id, t); }}
							>×</button>
						</span>
					{/each}
					<form
						class="inline-flex items-center gap-1.5"
						onsubmit={(e) => { e.preventDefault(); void submitTag(s.id); }}
					>
						<input
							type="text"
							aria-label="Add series tag"
							bind:value={newTagInput}
							placeholder="Add tag..."
							maxlength="32"
							class="px-2.5 py-1 bg-surface-elevated border border-edge rounded-lg text-xs text-ink placeholder-ink-muted focus:outline-none focus:border-accent w-32"
						/>
						<Button type="submit" variant="secondary" size="sm">Add</Button>
					</form>
				</div>

				{#if s.overview}
					<p class="text-sm text-ink-secondary leading-relaxed">{s.overview}</p>
				{/if}

				{#if s.genres && s.genres.length > 0}
					<div class="flex flex-wrap gap-1.5">
						{#each s.genres as g}
							<span class="px-2.5 py-0.5 rounded-full text-xs bg-surface-elevated text-ink-secondary border border-edge font-medium">{g}</span>
						{/each}
					</div>
				{/if}

				<!-- Interactive Season Selector Tabs & Episode List -->
				{#if sortedSeasons.length > 0}
					<div class="space-y-3">
						<div class="flex items-center gap-1.5 overflow-x-auto pb-1 no-scrollbar" role="tablist" aria-label="Seasons">
							{#each sortedSeasons as season, idx}
								<button
									type="button"
									role="tab"
									aria-selected={activeSeasonIndex === idx}
									onclick={() => { activeSeasonIndex = idx; }}
									class="px-3.5 py-1.5 rounded-xl text-xs font-semibold whitespace-nowrap shrink-0 transition-colors border {activeSeasonIndex === idx
										? 'bg-accent text-accent-ink border-accent'
										: 'bg-surface-elevated text-ink-secondary border-edge hover:text-ink'}"
								>
									{season.title || `Season ${season.season_number}`} ({season.episodes.length})
								</button>
							{/each}
						</div>

						{#if currentSeason}
							<div class="space-y-2.5">
								{#each [...currentSeason.episodes].sort((a, b) => a.episode_number - b.episode_number) as ep}
									{@const epDone = mediaStore.isCompleted(ep.id)}
									{@const epProg = mediaStore.getProgressRatio(ep.id)}
									{@const epVer = ep.versions[0]}
									<div class="group/ep p-3 rounded-xl bg-surface-inset border border-edge hover:border-accent/40 transition-colors flex flex-col sm:flex-row sm:items-center justify-between gap-3">
										<div class="flex items-start sm:items-center gap-3 min-w-0 flex-1">
											<div class="relative w-28 h-16 rounded-lg overflow-hidden bg-surface border border-edge shrink-0">
												<img
													src={ep.thumbnail_path || mediaApi.getThumbnailUrl(ep.id)}
													alt={ep.title}
													class="w-full h-full object-cover"
													loading="lazy"
												/>
												{#if epProg > 0 && !epDone}
													<div class="absolute bottom-0 inset-x-0 h-1 bg-slate-800/80">
														<div class="h-full bg-accent" style="width: {Math.min(100, Math.round(epProg * 100))}%"></div>
													</div>
												{/if}
											</div>

											<div class="min-w-0 space-y-1">
												<div class="flex flex-wrap items-center gap-1.5 text-xs">
													<span class="font-mono font-bold text-accent">E{ep.episode_number}</span>
													<span class="font-bold text-ink truncate">{ep.title}</span>
													{#if epDone}
														<Badge variant="success" size="sm">Played</Badge>
													{/if}
												</div>
												{#if ep.overview}
													<p class="text-xs text-ink-muted line-clamp-2">{ep.overview}</p>
												{/if}
												<div class="flex flex-wrap items-center gap-1.5 text-[11px] text-ink-muted">
													<span>{mediaStore.formatDuration(ep.duration_secs)}</span>
													{#if epVer}
														<span class="px-1.5 py-0.2 rounded bg-surface-elevated border border-edge font-mono text-ink-secondary">
															{epVer.resolution} {epVer.video_codec.toUpperCase()}
														</span>
														{#if epVer.audio_streams?.length}
															<span class="px-1.5 py-0.2 rounded bg-surface-elevated border border-edge">
																{epVer.audio_streams.length} Audio ({formatTrackLang(epVer.audio_streams[0].language)})
															</span>
														{/if}
														{#if epVer.subtitle_streams?.length}
															<span class="px-1.5 py-0.2 rounded bg-surface-elevated border border-edge">
																{epVer.subtitle_streams.length} CC
															</span>
														{/if}
													{/if}
												</div>
											</div>
										</div>

										<div class="flex items-center gap-2 shrink-0 self-end sm:self-center">
											<Button
												variant="ghost"
												size="sm"
												onclick={() => {
													if (epDone) void mediaStore.markUnplayed(ep.id);
													else void mediaStore.markPlayed(ep.id, ep.duration_secs);
												}}
											>
												{epDone ? 'Unplayed' : 'Played'}
											</Button>
											<Button
												variant="primary"
												size="sm"
												onclick={() => {
													const id = ep.id;
													const ver = epVer?.version_id;
													const title = `${s.title} — ${ep.title}`;
													const sub = `Season ${ep.season_number} • Episode ${ep.episode_number}`;
													mediaStore.selectSeries(null);
													onPlayMedia?.(id, ver, title, sub);
												}}
											>
												{epProg > 0 && !epDone ? 'Resume' : 'Play'}
											</Button>
										</div>
									</div>
								{/each}
							</div>
						{/if}
					</div>
				{/if}
			</div>
		</div>
	</div>
{/if}

<!-- Photo Lightbox Preview Modal -->
{#if mediaStore.selectedPhoto}
	{@const p = mediaStore.selectedPhoto}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-6 bg-black/85 animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-labelledby="photo-preview-title"
		use:focusTrap={{ onClose: () => mediaStore.selectPhoto(null) }}
	>
		<div class="relative w-full max-w-4xl bg-surface border border-edge rounded-2xl shadow-2xl overflow-hidden flex flex-col max-h-[90dvh]">
			<div class="flex items-center justify-between p-4 border-b border-edge bg-surface-inset">
				<div class="min-w-0">
					<h2 id="photo-preview-title" class="text-base font-bold text-ink truncate">{p.title}</h2>
					<div class="text-xs text-ink-muted flex flex-wrap gap-2 mt-0.5">
						{#if p.width && p.height}<span>{p.width} × {p.height}</span>{/if}
						{#if p.date_taken && !Number.isNaN(Date.parse(p.date_taken))}<span>• {new Date(p.date_taken).toLocaleDateString()}</span>{/if}
						{#if p.camera_make || p.camera_model}<span>• {[p.camera_make, p.camera_model].filter(Boolean).join(' ')}</span>{/if}
					</div>
				</div>
				<button
					type="button"
					class="text-ink-muted hover:text-ink p-1.5 rounded-lg hover:bg-surface-elevated transition-colors"
					onclick={() => mediaStore.selectPhoto(null)}
					aria-label="Close photo preview"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<div class="flex-1 bg-black flex items-center justify-center overflow-auto p-2 sm:p-4 min-h-[240px]">
				<img
					src={mediaApi.getPhotoThumbnailUrl(p.id, 1080)}
					alt={p.title}
					onerror={(e) => {
						const img = e.currentTarget as HTMLImageElement;
						if (!img.dataset.fallbackApplied) {
							img.dataset.fallbackApplied = '1';
							img.src = mediaApi.getPhotoUrl(p.id);
						}
					}}
					class="max-w-full max-h-[60dvh] object-contain rounded-lg"
				/>
			</div>

			<!-- EXIF & GPS Telemetry Bar -->
			<div
				class="px-4 py-2.5 border-t border-edge bg-surface-elevated/90 flex flex-wrap items-center gap-2 text-[11px]"
				data-testid="photo-exif-drawer"
			>
				{#if p.camera_make || p.camera_model}
					<span class="px-2 py-0.5 rounded-md bg-surface border border-edge text-ink font-medium">
						Camera: {[p.camera_make, p.camera_model].filter(Boolean).join(' ')}
					</span>
				{/if}
				{#if p.lens_model}
					<span class="px-2 py-0.5 rounded-md bg-surface border border-edge text-ink">
						Lens: {p.lens_model}
					</span>
				{/if}
				{#if p.focal_length_mm != null}
					<span class="px-2 py-0.5 rounded-md bg-surface border border-edge text-ink">
						{Math.round(p.focal_length_mm)}mm
					</span>
				{/if}
				{#if p.f_number != null}
					<span class="px-2 py-0.5 rounded-md bg-surface border border-edge text-ink">
						f/{p.f_number.toFixed(1)}
					</span>
				{/if}
				{#if p.exposure_time_sec != null && p.exposure_time_sec > 0}
					<span class="px-2 py-0.5 rounded-md bg-surface border border-edge text-ink">
						{p.exposure_time_sec < 1
							? `1/${Math.max(1, Math.round(1 / p.exposure_time_sec))}s`
							: `${p.exposure_time_sec.toFixed(1)}s`}
					</span>
				{/if}
				{#if p.iso != null}
					<span class="px-2 py-0.5 rounded-md bg-surface border border-edge text-ink">
						ISO {p.iso}
					</span>
				{/if}
				{#if p.gps_latitude != null && p.gps_longitude != null}
					<button
						type="button"
						onclick={() => mediaStore.openPhotoOnMap(p.id)}
						data-testid="photo-view-on-map-btn"
						class="px-2.5 py-0.5 rounded-md bg-emerald-500/15 border border-emerald-500/40 text-emerald-300 font-medium hover:bg-emerald-500/25 transition-colors"
					>
						GPS: {p.gps_latitude.toFixed(4)}°, {p.gps_longitude.toFixed(4)}° · View on Map
					</button>
				{/if}
			</div>

			<div class="flex flex-wrap items-center justify-between gap-2 p-3 sm:p-4 border-t border-edge bg-surface-inset text-xs">
				<span class="text-ink-muted truncate max-w-md">{p.file_id}</span>
				<div class="flex flex-wrap items-center gap-2 shrink-0">
					<Button
						variant="outline"
						size="sm"
						onclick={() => mediaStore.openPhotoEditor(p)}
						data-testid="photo-edit-btn"
					>
						Edit Photo
					</Button>
					<Button
						variant="outline"
						size="sm"
						onclick={() => {
							const idx = Math.max(
								0,
								mediaStore.filteredPhotos.findIndex((item) => item.id === p.id)
							);
							const list = mediaStore.filteredPhotos.length > 0 ? mediaStore.filteredPhotos : [p];
							mediaStore.selectPhoto(null);
							mediaStore.openSlideshow(list, idx);
						}}
						data-testid="photo-lightbox-slideshow-btn"
					>
						Slideshow
					</Button>
					<a
						href={mediaApi.getPhotoUrl(p.id)}
						download={p.title}
						class="px-3 py-1.5 rounded-lg bg-accent text-accent-ink font-medium hover:bg-accent-hover transition-colors"
					>
						Download Original
					</a>
					<Button variant="ghost" size="sm" onclick={() => mediaStore.selectPhoto(null)}>
						Close
					</Button>
				</div>
			</div>
		</div>
	</div>
{/if}

<AddToCollectionPlaylistModal />
