<script lang="ts">
	import { castStore } from '../../stores/casting.svelte';
	import { playerStore } from '../../stores/player.svelte';
	import { formatCastTime } from '../../types/casting';
	import Badge from '../Badge.svelte';
	import Button from '../Button.svelte';

	async function resumeLocally() {
		const s = castStore.activeCastSession;
		if (!s) return;
		const { media_id, version_id, title, subtitle, position_secs } = s;
		await castStore.stopSession();
		await playerStore.loadAndPlay(media_id, version_id, title, subtitle);
		playerStore.currentTime = position_secs;
	}
</script>

{#if castStore.activeCastSession && castStore.activeCastSession.playback_state !== 'Stopped' && !castStore.isPickerOpen && !playerStore.activeSession}
	{@const sess = castStore.activeCastSession}
	<div
		class="fixed bottom-4 right-4 left-4 sm:left-auto sm:w-[440px] z-40 rounded-2xl bg-surface/95 backdrop-blur-md border border-accent/40 shadow-2xl p-3.5 flex items-center justify-between gap-3"
		role="region"
		aria-label="Active remote cast controller"
	>
		<div class="min-w-0 flex-1">
			<div class="flex items-center gap-2">
				<Badge variant={sess.playback_state === 'Playing' ? 'success' : 'warning'}>
					{sess.playback_state}
				</Badge>
				<span class="text-xs font-bold text-ink truncate">{sess.target_name}</span>
			</div>
			<p class="text-xs text-ink-secondary truncate mt-1">
				{sess.title} · <span class="font-mono text-ink-muted">{formatCastTime(sess.position_secs)} / {formatCastTime(sess.duration_secs)}</span>
			</p>
		</div>
		<div class="flex items-center gap-1.5 shrink-0">
			<Button size="sm" variant="primary" onclick={() => void castStore.togglePlayPause()}>
				{sess.playback_state === 'Playing' ? 'Pause' : 'Play'}
			</Button>
			<Button size="sm" variant="secondary" onclick={() => void resumeLocally()}>
				Pull Back
			</Button>
			<Button size="sm" variant="secondary" onclick={() => castStore.openPicker(false)}>
				Remote
			</Button>
		</div>
	</div>
{/if}
