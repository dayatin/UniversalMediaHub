<script lang="ts">
	import { onMount } from 'svelte';
	import { mediaApi } from '../../api/media';
	import { mediaStore } from '../../stores/media.svelte';
	import Button from '../Button.svelte';

	let searchInput = $state(mediaStore.aiSearchQuery);
	let renameDrafts = $state<Record<string, string>>({});
	let mergeTargets = $state<Record<string, string>>({});

	const activePerson = $derived(
		mediaStore.selectedPersonId
			? mediaStore.aiPeople.find((p) => p.person_id === mediaStore.selectedPersonId) ?? null
			: null
	);

	onMount(() => {
		void mediaStore.loadAiWorkspace();
	});

	function submitSearch(q: string) {
		searchInput = q;
		void mediaStore.runAiSemanticSearch(q);
	}
</script>

<div class="space-y-5" data-testid="photo-people-ai-view">
	<!-- Privacy-First Local AI Status & Governor Controls -->
	<div
		class="p-4 rounded-2xl bg-surface-elevated border border-edge flex flex-col lg:flex-row lg:items-center justify-between gap-4"
		data-testid="ai-status-banner"
	>
		<div class="space-y-1">
			<div class="flex flex-wrap items-center gap-2">
				<h3 class="text-sm font-bold text-ink">Privacy-First Local AI</h3>
				{#if mediaStore.aiStatus?.enabled}
					<span class="px-2 py-0.5 rounded-full text-[11px] font-semibold bg-emerald-500/15 border border-emerald-500/40 text-emerald-300">
						Local Embedded Active · 0 Outbound Network
					</span>
				{:else}
					<span class="px-2 py-0.5 rounded-full text-[11px] font-semibold bg-surface border border-edge text-ink-muted">
						Disabled by Default (0 MB RAM)
					</span>
				{/if}
			</div>

			{#if mediaStore.aiStatus?.enabled}
				<p class="text-xs text-ink-muted">
					ONNX Models: {mediaStore.aiStatus.onnx_models_detected.length > 0
						? mediaStore.aiStatus.onnx_models_detected.join(', ')
						: 'Built-in Local Vision'}
					· Indexed: {mediaStore.aiStatus.stats.indexed_photos} photos
					· Faces: {mediaStore.aiStatus.stats.total_clusters} people
					· RAM Cap: {mediaStore.aiStatus.governor.memory_cap_mb} MB ({mediaStore.aiStatus.estimated_ai_ram_mb} MB est.)
					· {mediaStore.aiStatus.governor.is_yielding_to_playback ? 'Yielding to Playback' : 'Ready'}
				</p>
			{:else}
				<p class="text-xs text-ink-muted">
					Runs strictly offline with zero external telemetry. Start <code>umh-host</code> with
					<code>UMH_ENABLE_LOCAL_AI=1</code> to enable local face clustering and semantic scene search.
				</p>
			{/if}
		</div>

		{#if mediaStore.aiStatus?.enabled}
			<div class="flex items-center gap-2 shrink-0">
				<Button
					variant="primary"
					size="sm"
					loading={mediaStore.isAiIndexing}
					onclick={() => void mediaStore.triggerAiIndex(false, true)}
					data-testid="ai-index-btn"
				>
					Index Photos Locally
				</Button>
				<Button
					variant="outline"
					size="sm"
					loading={mediaStore.isAiIndexing}
					onclick={() => void mediaStore.triggerAiIndex(true, true)}
				>
					Re-Index All
				</Button>
			</div>
		{/if}
	</div>

	<!-- Natural-Language Semantic & Object Search -->
	<div class="p-4 rounded-2xl bg-surface-elevated border border-edge space-y-3">
		<form
			onsubmit={(e) => {
				e.preventDefault();
				submitSearch(searchInput);
			}}
			class="flex flex-wrap gap-2"
			data-testid="ai-smart-search-form"
		>
			<input
				type="search"
				bind:value={searchInput}
				disabled={!mediaStore.aiStatus?.enabled}
				placeholder={mediaStore.aiStatus?.enabled
					? "Smart search objects ('beach', 'sunset', 'forest') or person name ('Alex')..."
					: 'Enable UMH_ENABLE_LOCAL_AI=1 to run local semantic search'}
				aria-label="Smart semantic photo search"
				data-testid="ai-smart-search-input"
				class="flex-1 min-w-[220px] px-3 py-2 rounded-xl bg-surface border border-edge text-xs text-ink placeholder:text-ink-muted disabled:opacity-50"
			/>
			<Button
				type="submit"
				variant="primary"
				size="sm"
				disabled={!mediaStore.aiStatus?.enabled}
				data-testid="ai-smart-search-btn"
			>
				Smart Search
			</Button>
			{#if mediaStore.aiSearchHits.length > 0 || mediaStore.aiSearchQuery}
				<Button
					variant="ghost"
					size="sm"
					onclick={() => {
						searchInput = '';
						void mediaStore.runAiSemanticSearch('');
					}}
				>
					Clear
				</Button>
			{/if}
		</form>

		{#if mediaStore.aiStatus?.enabled}
			<div class="flex flex-wrap items-center gap-1.5 text-[11px]">
				<span class="text-ink-muted mr-1">Try concepts:</span>
				{#each ['beach', 'sunset', 'forest', 'night', 'people', 'sky'] as preset}
					<button
						type="button"
						onclick={() => submitSearch(preset)}
						class="px-2 py-0.5 rounded-full bg-surface border border-edge text-ink-muted hover:text-ink hover:border-accent/60 transition-colors"
					>
						{preset}
					</button>
				{/each}
			</div>
		{/if}

		{#if mediaStore.aiSearchHits.length > 0}
			<div class="space-y-2 pt-2 border-t border-edge" data-testid="ai-search-results">
				<div class="text-xs font-semibold text-ink">
					{mediaStore.aiSearchHits.length} Semantic Match{mediaStore.aiSearchHits.length === 1 ? '' : 'es'} for "{mediaStore.aiSearchQuery}"
				</div>
				<div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-3">
					{#each mediaStore.aiSearchHits as hit (hit.photo.id)}
						<button
							type="button"
							onclick={() => mediaStore.selectPhoto(hit.photo)}
							data-testid="ai-search-hit-card"
							class="group relative rounded-xl overflow-hidden border border-edge hover:border-accent/70 bg-surface aspect-square text-left"
						>
							<img
								src={mediaApi.getPhotoThumbnailUrl(hit.photo.id, 320)}
								alt={hit.photo.title}
								class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
							/>
							<span class="absolute top-1.5 right-1.5 px-1.5 py-0.5 rounded-full bg-black/75 text-[10px] font-semibold text-emerald-300">
								{Math.min(99, Math.round(hit.score * 100))}%
							</span>
							<div class="absolute inset-x-0 bottom-0 p-2 bg-gradient-to-t from-black/90 via-black/50 to-transparent">
								<div class="text-[11px] font-semibold text-white truncate">{hit.photo.title}</div>
								<div class="text-[10px] text-white/75 truncate">
									{[...hit.matched_people, ...hit.tags].slice(0, 3).join(' · ')}
								</div>
							</div>
						</button>
					{/each}
				</div>
			</div>
		{/if}
	</div>

	<!-- People Biometric Face Clusters -->
	<div class="space-y-3" data-testid="people-clusters-section">
		{#if activePerson}
			<div class="p-3 rounded-2xl bg-surface-elevated border border-edge flex flex-wrap items-center justify-between gap-2">
				<div>
					<button
						type="button"
						onclick={() => void mediaStore.openPersonCluster(null)}
						class="text-xs text-accent hover:underline font-medium"
					>
						← All People
					</button>
					<h4 class="text-base font-bold text-ink mt-0.5">
						{activePerson.name || `Unnamed Person (${activePerson.person_id})`}
					</h4>
					<p class="text-xs text-ink-muted">
						{mediaStore.selectedPersonPhotos.length} photo{mediaStore.selectedPersonPhotos.length === 1 ? '' : 's'}
					</p>
				</div>
				{#if mediaStore.selectedPersonPhotos.length > 0}
					<Button
						variant="primary"
						size="sm"
						onclick={() => mediaStore.openSlideshow(mediaStore.selectedPersonPhotos, 0)}
					>
						Slideshow
					</Button>
				{/if}
			</div>

			<div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-3">
				{#each mediaStore.selectedPersonPhotos as photo (photo.id)}
					<button
						type="button"
						onclick={() => mediaStore.selectPhoto(photo)}
						class="group relative rounded-xl overflow-hidden border border-edge bg-surface aspect-square text-left"
					>
						<img
							src={mediaApi.getPhotoThumbnailUrl(photo.id, 320)}
							alt={photo.title}
							class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
						/>
						<div class="absolute inset-x-0 bottom-0 p-2 bg-gradient-to-t from-black/85 to-transparent text-[11px] text-white truncate">
							{photo.title}
						</div>
					</button>
				{/each}
			</div>
		{:else if mediaStore.aiPeople.length > 0}
			<h4 class="text-sm font-bold text-ink">People & Face Clusters ({mediaStore.aiPeople.length})</h4>
			<div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4" data-testid="people-clusters-grid">
				{#each mediaStore.aiPeople as person (person.person_id)}
					<div
						class="rounded-2xl border border-edge bg-surface-elevated p-3 space-y-3"
						data-testid="person-cluster-card"
					>
						<button
							type="button"
							onclick={() => void mediaStore.openPersonCluster(person.person_id)}
							class="w-full flex items-center gap-3 text-left group"
						>
							<img
								src={mediaApi.getPhotoThumbnailUrl(person.representative_photo_id, 320)}
								alt={person.name || person.person_id}
								class="w-16 h-16 rounded-full object-cover border-2 border-accent/60 shrink-0 group-hover:scale-105 transition-transform"
							/>
							<div class="min-w-0 flex-1">
								<div class="text-sm font-bold text-ink truncate">
									{person.name || 'Unnamed Person'}
								</div>
								<div class="text-[11px] text-ink-muted">
									{person.photo_count} photo{person.photo_count === 1 ? '' : 's'} · {person.face_count} detection{person.face_count === 1 ? '' : 's'}
								</div>
							</div>
						</button>

						<form
							onsubmit={(e) => {
								e.preventDefault();
								const nextName = renameDrafts[person.person_id] ?? person.name ?? '';
								if (nextName.trim()) {
									void mediaStore.renamePersonCluster(person.person_id, nextName).then(() => {
										renameDrafts = { ...renameDrafts, [person.person_id]: '' };
									});
								}
							}}
							class="flex items-center gap-1.5"
						>
							<input
								type="text"
								value={renameDrafts[person.person_id] ?? person.name ?? ''}
								oninput={(e) => {
									renameDrafts = { ...renameDrafts, [person.person_id]: e.currentTarget.value };
								}}
								placeholder="Name person..."
								aria-label="Name person cluster"
								data-testid="person-rename-input"
								class="flex-1 min-w-0 px-2.5 py-1 rounded-lg bg-surface border border-edge text-xs text-ink placeholder:text-ink-muted"
							/>
							<Button type="submit" variant="outline" size="sm" data-testid="person-rename-btn">
								Save
							</Button>
						</form>

						{#if mediaStore.aiPeople.length > 1}
							<div class="flex items-center gap-1.5 text-[11px]">
								<select
									value={mergeTargets[person.person_id] ?? ''}
									onchange={(e) => {
										mergeTargets = { ...mergeTargets, [person.person_id]: e.currentTarget.value };
									}}
									aria-label="Merge into person"
									class="flex-1 min-w-0 px-2 py-1 rounded-lg bg-surface border border-edge text-ink"
								>
									<option value="">Merge into...</option>
									{#each mediaStore.aiPeople.filter((o) => o.person_id !== person.person_id) as other}
										<option value={other.person_id}>
											{other.name || other.person_id} ({other.photo_count})
										</option>
									{/each}
								</select>
								<Button
									variant="ghost"
									size="sm"
									disabled={!mergeTargets[person.person_id]}
									onclick={() => {
										const tgt = mergeTargets[person.person_id];
										if (tgt) void mediaStore.mergePeopleClusters(person.person_id, tgt);
									}}
								>
									Merge
								</Button>
							</div>
						{/if}
					</div>
				{/each}
			</div>
		{:else}
			<div class="p-8 text-center rounded-2xl border border-edge bg-surface/60 text-xs text-ink-muted">
				{#if mediaStore.aiStatus?.enabled}
					No face clusters indexed yet. Click <strong>Index Photos Locally</strong> above to classify objects and cluster faces offline.
				{:else}
					Local AI face clustering is currently disabled. Set <code>UMH_ENABLE_LOCAL_AI=1</code> to cluster people strictly offline.
				{/if}
			</div>
		{/if}
	</div>
</div>
