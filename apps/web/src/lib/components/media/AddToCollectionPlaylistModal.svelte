<script lang="ts">
	import { mediaStore } from '../../stores/media.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import Button from '../Button.svelte';

	let newPlaylistName = $state('');
	let newCollectionName = $state('');

	async function handleCreatePlaylist(e: Event) {
		e.preventDefault();
		const target = mediaStore.addToListTarget;
		const clean = newPlaylistName.trim();
		if (!clean || !target) return;
		newPlaylistName = '';
		const domain = target.kind === 'track' ? 'music' : 'video';
		const pl = await mediaStore.createPlaylist(clean, '', domain);
		if (pl) {
			await mediaStore.addToPlaylist(pl.id, target.mediaId, target.kind);
		}
	}

	async function handleCreateCollection(e: Event) {
		e.preventDefault();
		const target = mediaStore.addToListTarget;
		const clean = newCollectionName.trim();
		if (!clean || !target) return;
		newCollectionName = '';
		const col = await mediaStore.createCollection(clean);
		if (col) {
			await mediaStore.addToCollection(col.id, target.mediaId, target.kind);
		}
	}
</script>

{#if mediaStore.isAddToListModalOpen && mediaStore.addToListTarget}
	{@const target = mediaStore.addToListTarget}
	<div
		class="fixed inset-0 z-[60] flex items-center justify-center p-4 bg-black/80 animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-labelledby="add-to-list-title"
		use:focusTrap={{ onClose: () => mediaStore.closeAddToListModal() }}
	>
		<div class="w-full max-w-lg bg-surface border border-edge rounded-2xl shadow-2xl overflow-hidden flex flex-col max-h-[88dvh]">
			<div class="px-5 py-4 border-b border-edge flex items-center justify-between bg-surface-inset">
				<div class="min-w-0">
					<h2 id="add-to-list-title" class="text-base font-bold text-ink">Save to Playlist or Collection</h2>
					<p class="text-xs text-ink-muted truncate mt-0.5">{target.title}</p>
				</div>
				<button
					type="button"
					class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors"
					onclick={() => mediaStore.closeAddToListModal()}
					aria-label="Close save dialog"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<div class="p-5 space-y-5 overflow-y-auto">
				<!-- Ordered Playlists -->
				<div class="space-y-2.5">
					<h3 class="text-xs font-semibold text-ink-muted uppercase tracking-wider">Custom Playlists</h3>
					{#if mediaStore.playlists.length > 0}
						<div class="space-y-1.5">
							{#each mediaStore.playlists as pl}
								{@const existingEntry = pl.items.find((i) => i.media_id === target.mediaId)}
								<div class="flex items-center justify-between gap-2 px-3 py-2 rounded-xl bg-surface-inset border border-edge">
									<div class="min-w-0">
										<div class="text-xs font-semibold text-ink truncate">{pl.name}</div>
										<div class="text-[11px] text-ink-muted">{pl.item_count} item(s) · {pl.media_domain}</div>
									</div>
									{#if existingEntry}
										<Button
											size="sm"
											variant="secondary"
											onclick={() => { void mediaStore.removeFromPlaylist(pl.id, existingEntry.item_id); }}
										>
											Added ✓
										</Button>
									{:else}
										<Button
											size="sm"
											variant="primary"
											onclick={() => { void mediaStore.addToPlaylist(pl.id, target.mediaId, target.kind); }}
										>
											+ Add
										</Button>
									{/if}
								</div>
							{/each}
						</div>
					{/if}
					<form onsubmit={handleCreatePlaylist} class="flex items-center gap-2 pt-1">
						<input
							type="text"
							aria-label="New playlist name"
							bind:value={newPlaylistName}
							placeholder="Create new playlist..."
							maxlength="80"
							class="flex-1 px-3 py-1.5 bg-surface-elevated border border-edge rounded-xl text-xs text-ink placeholder-ink-muted focus:outline-none focus:border-accent"
						/>
						<Button type="submit" size="sm" variant="secondary">Create &amp; Add</Button>
					</form>
				</div>

				<!-- Curated Collections -->
				<div class="space-y-2.5 pt-2 border-t border-edge">
					<h3 class="text-xs font-semibold text-ink-muted uppercase tracking-wider">Collections</h3>
					{#if mediaStore.collections.length > 0}
						<div class="space-y-1.5">
							{#each mediaStore.collections as col}
								{@const inCol = col.items.some((i) => i.media_id === target.mediaId)}
								<div class="flex items-center justify-between gap-2 px-3 py-2 rounded-xl bg-surface-inset border border-edge">
									<div class="min-w-0">
										<div class="text-xs font-semibold text-ink truncate">{col.name}</div>
										<div class="text-[11px] text-ink-muted">{col.item_count} item(s)</div>
									</div>
									{#if inCol}
										<Button
											size="sm"
											variant="secondary"
											onclick={() => { void mediaStore.removeFromCollection(col.id, target.mediaId); }}
										>
											In Collection ✓
										</Button>
									{:else}
										<Button
											size="sm"
											variant="primary"
											onclick={() => { void mediaStore.addToCollection(col.id, target.mediaId, target.kind); }}
										>
											+ Add
										</Button>
									{/if}
								</div>
							{/each}
						</div>
					{/if}
					<form onsubmit={handleCreateCollection} class="flex items-center gap-2 pt-1">
						<input
							type="text"
							aria-label="New collection name"
							bind:value={newCollectionName}
							placeholder="Create new collection..."
							maxlength="80"
							class="flex-1 px-3 py-1.5 bg-surface-elevated border border-edge rounded-xl text-xs text-ink placeholder-ink-muted focus:outline-none focus:border-accent"
						/>
						<Button type="submit" size="sm" variant="secondary">Create &amp; Add</Button>
					</form>
				</div>
			</div>

			<div class="px-5 py-3 border-t border-edge bg-surface-inset flex justify-end">
				<Button size="sm" variant="ghost" onclick={() => mediaStore.closeAddToListModal()}>Done</Button>
			</div>
		</div>
	</div>
{/if}
