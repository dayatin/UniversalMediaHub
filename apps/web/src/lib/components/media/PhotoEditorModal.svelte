<script lang="ts">
	import { onMount } from 'svelte';
	import { mediaApi } from '../../api/media';
	import { mediaStore } from '../../stores/media.svelte';
	import { toast } from '../../stores/toast.svelte';
	import { focusTrap } from '../../actions/focusTrap';
	import type { Photo, PhotoVersionRecord } from '../../types/media';
	import Button from '../Button.svelte';

	interface Props {
		photo: Photo;
		onClose: () => void;
	}

	type FilterPreset = 'none' | 'vivid' | 'mono' | 'warm' | 'cool' | 'sepia';
	type CropAspect = 'none' | '16:9' | '4:3' | '1:1' | 'custom';

	let { photo, onClose }: Props = $props();

	let canvasEl = $state<HTMLCanvasElement | null>(null);
	let loadedImg = $state<HTMLImageElement | null>(null);
	let isReadOnly = $state(false);
	let versions = $state<PhotoVersionRecord[]>([]);
	let isSaving = $state(false);

	// Non-destructive parameter stack
	let rotationDeg = $state<number>(0);
	let flipH = $state(false);
	let flipV = $state(false);
	let exposure = $state(0); // -60..+60
	let contrast = $state(0); // -60..+60
	let saturation = $state(0); // -100..+100
	let warmth = $state(0); // -40..+40
	let preset = $state<FilterPreset>('none');
	let cropAspect = $state<CropAspect>('none');
	let cropInsetPct = $state(0); // 0..30% uniform/custom trim

	function resetAdjustments() {
		rotationDeg = 0;
		flipH = false;
		flipV = false;
		exposure = 0;
		contrast = 0;
		saturation = 0;
		warmth = 0;
		preset = 'none';
		cropAspect = 'none';
		cropInsetPct = 0;
	}

	function computeCropRect(srcW: number, srcH: number): { sx: number; sy: number; sw: number; sh: number } {
		const insetX = (srcW * cropInsetPct) / 100;
		const insetY = (srcH * cropInsetPct) / 100;
		let sx = insetX;
		let sy = insetY;
		let sw = Math.max(16, srcW - insetX * 2);
		let sh = Math.max(16, srcH - insetY * 2);

		let targetRatio: number | null = null;
		if (cropAspect === '16:9') targetRatio = 16 / 9;
		else if (cropAspect === '4:3') targetRatio = 4 / 3;
		else if (cropAspect === '1:1') targetRatio = 1;

		if (targetRatio) {
			const curRatio = sw / sh;
			if (curRatio > targetRatio) {
				const newW = sh * targetRatio;
				sx += (sw - newW) / 2;
				sw = newW;
			} else {
				const newH = sw / targetRatio;
				sy += (sh - newH) / 2;
				sh = newH;
			}
		}
		return { sx, sy, sw, sh };
	}

	function buildFilterString(): string {
		let br = 100 + exposure;
		let ct = 100 + contrast;
		let sat = 100 + saturation;
		let sep = 0;
		let hue = 0;

		if (preset === 'vivid') {
			ct += 12;
			sat += 35;
		} else if (preset === 'mono') {
			sat = 0;
			ct += 15;
		} else if (preset === 'warm') {
			sep = 22;
			br += 5;
		} else if (preset === 'cool') {
			hue = 185;
			sat += 10;
		} else if (preset === 'sepia') {
			sep = 75;
		}
		if (warmth > 0) sep = Math.min(100, sep + warmth);
		else if (warmth < 0) hue += warmth * 0.8;

		return `brightness(${Math.max(20, br)}%) contrast(${Math.max(25, ct)}%) saturate(${Math.max(0, sat)}%) sepia(${sep}%) hue-rotate(${hue}deg)`;
	}

	function renderIntoCanvas(target: HTMLCanvasElement, img: HTMLImageElement, maxPreviewDim: number | null) {
		const rotatedSwap = rotationDeg % 180 !== 0;
		const crop = computeCropRect(img.naturalWidth || photo.width, img.naturalHeight || photo.height);
		let outW = rotatedSwap ? crop.sh : crop.sw;
		let outH = rotatedSwap ? crop.sw : crop.sh;

		if (maxPreviewDim && Math.max(outW, outH) > maxPreviewDim) {
			const scale = maxPreviewDim / Math.max(outW, outH);
			outW = Math.max(1, Math.round(outW * scale));
			outH = Math.max(1, Math.round(outH * scale));
		} else {
			outW = Math.max(1, Math.round(outW));
			outH = Math.max(1, Math.round(outH));
		}

		target.width = outW;
		target.height = outH;
		const ctx = target.getContext('2d');
		if (!ctx) return;

		ctx.save();
		ctx.clearRect(0, 0, outW, outH);
		ctx.filter = buildFilterString();
		ctx.translate(outW / 2, outH / 2);
		ctx.rotate((rotationDeg * Math.PI) / 180);
		ctx.scale(flipH ? -1 : 1, flipV ? -1 : 1);

		const drawW = rotatedSwap ? outH : outW;
		const drawH = rotatedSwap ? outW : outH;
		ctx.drawImage(img, crop.sx, crop.sy, crop.sw, crop.sh, -drawW / 2, -drawH / 2, drawW, drawH);
		ctx.restore();
	}

	$effect(() => {
		void rotationDeg;
		void flipH;
		void flipV;
		void exposure;
		void contrast;
		void saturation;
		void warmth;
		void preset;
		void cropAspect;
		void cropInsetPct;
		if (canvasEl && loadedImg) {
			renderIntoCanvas(canvasEl, loadedImg, 900);
		}
	});

	async function loadVersionsAndImage() {
		const [verRes] = await Promise.all([
			mediaApi.getPhotoVersions(photo.id).catch(() => null)
		]);
		if (verRes) {
			isReadOnly = verRes.is_readonly;
			versions = verRes.versions ?? [];
		}

		const img = new Image();
		img.onload = () => {
			loadedImg = img;
			if (canvasEl) renderIntoCanvas(canvasEl, img, 900);
		};
		img.src = mediaApi.getPhotoUrl(photo.id);
	}

	onMount(() => {
		void loadVersionsAndImage();
	});

	async function commitSave(mode: 'copy' | 'version') {
		if (!loadedImg || isReadOnly || isSaving) return;
		isSaving = true;
		try {
			const offscreen = document.createElement('canvas');
			renderIntoCanvas(offscreen, loadedImg, null);
			const blob = await new Promise<Blob | null>((resolve) =>
				offscreen.toBlob((b) => resolve(b), 'image/jpeg', 0.92)
			);
			if (!blob) throw new Error('Canvas export failed');

			const res = await mediaApi.savePhotoEdit(photo.id, blob, mode, 'jpg');
			versions = res.versions ?? [];
			await mediaStore.loadPhotoViews();
			if (mode === 'copy') {
				toast.success('Saved Edited Copy', `Created "${res.photo.title}" without altering original`);
			} else {
				toast.success('Saved New VFS Version', 'Original archived safely for one-click restore');
				await loadVersionsAndImage();
			}
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to save edit: ' + msg);
		} finally {
			isSaving = false;
		}
	}

	async function handleRestore(versionTimestampMs: number) {
		if (isReadOnly || isSaving) return;
		isSaving = true;
		try {
			await mediaApi.restorePhotoVersion(photo.id, versionTimestampMs);
			await mediaStore.loadPhotoViews();
			resetAdjustments();
			await loadVersionsAndImage();
			toast.success('Restored Original Version', 'Reverted photo cleanly from .umh-versions');
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Restore failed: ' + msg);
		} finally {
			isSaving = false;
		}
	}
</script>

<div
	use:focusTrap={{ onClose }}
	role="dialog"
	aria-modal="true"
	aria-labelledby="photo-editor-title"
	data-testid="photo-editor-modal"
	class="fixed inset-0 z-50 flex items-center justify-center p-2 sm:p-5 bg-black/85 animate-fade-in"
>
	<div class="w-full max-w-6xl max-h-[92dvh] bg-surface border border-edge rounded-2xl shadow-2xl overflow-hidden flex flex-col">
		<!-- Header -->
		<div class="flex flex-wrap items-center justify-between gap-2 px-4 py-3 border-b border-edge bg-surface-inset">
			<div class="min-w-0">
				<h2 id="photo-editor-title" class="text-base font-bold text-ink truncate">
					Non-Destructive Photo Studio — {photo.title}
				</h2>
				<div class="text-xs text-ink-muted flex items-center gap-2">
					<span>Canvas pixel pipeline · Original protected via copy / VFS versioning</span>
					{#if isReadOnly}
						<span
							data-testid="editor-readonly-badge"
							class="px-2 py-0.5 rounded-full bg-amber-500/20 border border-amber-500/50 text-amber-300 font-semibold"
						>
							Read-Only Root
						</span>
					{/if}
				</div>
			</div>
			<div class="flex items-center gap-2">
				<Button variant="ghost" size="sm" onclick={resetAdjustments}>Reset</Button>
				<Button variant="ghost" size="sm" onclick={onClose}>Close</Button>
			</div>
		</div>

		<!-- Workspace Body -->
		<div class="flex-1 min-h-0 flex flex-col lg:flex-row overflow-hidden">
			<!-- Live Canvas Preview -->
			<div class="flex-1 bg-black/95 flex items-center justify-center p-4 overflow-auto min-h-[280px]">
				<canvas
					bind:this={canvasEl}
					data-testid="photo-editor-canvas"
					class="max-w-full max-h-[65dvh] rounded-lg shadow-xl border border-white/10"
				></canvas>
			</div>

			<!-- Controls Sidebar -->
			<div class="w-full lg:w-80 shrink-0 border-t lg:border-t-0 lg:border-l border-edge bg-surface-elevated p-4 overflow-y-auto space-y-4 text-xs">
				<!-- Transform & Crop -->
				<div class="space-y-2">
					<div class="font-semibold text-ink uppercase tracking-wider text-[11px]">Transform & Crop</div>
					<div class="grid grid-cols-3 gap-1.5">
						<button
							type="button"
							onclick={() => (rotationDeg = (rotationDeg + 90) % 360)}
							data-testid="editor-rotate-btn"
							class="px-2 py-1.5 rounded-lg bg-surface border border-edge hover:border-accent/60 text-ink font-medium"
						>
							Rotate 90°
						</button>
						<button
							type="button"
							onclick={() => (flipH = !flipH)}
							class="px-2 py-1.5 rounded-lg border font-medium {flipH
								? 'bg-accent text-accent-ink border-accent'
								: 'bg-surface border-edge text-ink'}"
						>
							Flip H
						</button>
						<button
							type="button"
							onclick={() => (flipV = !flipV)}
							class="px-2 py-1.5 rounded-lg border font-medium {flipV
								? 'bg-accent text-accent-ink border-accent'
								: 'bg-surface border-edge text-ink'}"
						>
							Flip V
						</button>
					</div>

					<div class="grid grid-cols-4 gap-1">
						{#each [['none', 'Orig'], ['1:1', '1:1'], ['4:3', '4:3'], ['16:9', '16:9']] as [ratio, label]}
							<button
								type="button"
								onclick={() => (cropAspect = ratio as CropAspect)}
								data-testid="editor-crop-{ratio}"
								class="px-2 py-1 rounded-md border text-[11px] font-medium {cropAspect === ratio
									? 'bg-accent text-accent-ink border-accent'
									: 'bg-surface border-edge text-ink-muted hover:text-ink'}"
							>
								{label}
							</button>
						{/each}
					</div>

					<label class="block">
						<span class="flex justify-between text-ink-muted mb-0.5">
							<span>Trim / Zoom Crop</span>
							<span>{cropInsetPct}%</span>
						</span>
						<input type="range" min="0" max="30" bind:value={cropInsetPct} class="w-full accent-accent" />
					</label>
				</div>

				<!-- Color & Exposure -->
				<div class="space-y-2 border-t border-edge pt-3">
					<div class="font-semibold text-ink uppercase tracking-wider text-[11px]">Tone & Color</div>
					<label class="block">
						<span class="flex justify-between text-ink-muted">
							<span>Exposure</span><span>{exposure > 0 ? `+${exposure}` : exposure}</span>
						</span>
						<input
							type="range"
							min="-50"
							max="50"
							bind:value={exposure}
							data-testid="editor-exposure-slider"
							class="w-full accent-accent"
						/>
					</label>
					<label class="block">
						<span class="flex justify-between text-ink-muted">
							<span>Contrast</span><span>{contrast > 0 ? `+${contrast}` : contrast}</span>
						</span>
						<input type="range" min="-50" max="50" bind:value={contrast} class="w-full accent-accent" />
					</label>
					<label class="block">
						<span class="flex justify-between text-ink-muted">
							<span>Saturation</span><span>{saturation > 0 ? `+${saturation}` : saturation}</span>
						</span>
						<input type="range" min="-100" max="100" bind:value={saturation} class="w-full accent-accent" />
					</label>
					<label class="block">
						<span class="flex justify-between text-ink-muted">
							<span>Warmth</span><span>{warmth > 0 ? `+${warmth}` : warmth}</span>
						</span>
						<input type="range" min="-35" max="35" bind:value={warmth} class="w-full accent-accent" />
					</label>
				</div>

				<!-- Filter Presets -->
				<div class="space-y-1.5 border-t border-edge pt-3">
					<div class="font-semibold text-ink uppercase tracking-wider text-[11px]">Filter Presets</div>
					<div class="grid grid-cols-3 gap-1.5">
						{#each [['none', 'Original'], ['vivid', 'Vivid'], ['mono', 'Mono'], ['warm', 'Warm Film'], ['cool', 'Cool Crisp'], ['sepia', 'Sepia']] as [id, label]}
							<button
								type="button"
								onclick={() => (preset = id as FilterPreset)}
								data-testid="editor-filter-{id}"
								class="px-2 py-1 rounded-lg border text-[11px] font-medium {preset === id
									? 'bg-accent text-accent-ink border-accent'
									: 'bg-surface border-edge text-ink-muted hover:text-ink'}"
							>
								{label}
							</button>
						{/each}
					</div>
				</div>

				<!-- Save Actions -->
				<div class="space-y-2 border-t border-edge pt-3">
					<Button
						variant="primary"
						size="sm"
						disabled={isReadOnly || isSaving}
						onclick={() => commitSave('copy')}
						class="w-full"
						data-testid="editor-save-copy-btn"
					>
						{isSaving ? 'Saving...' : 'Save Edited Copy (Original Untouched)'}
					</Button>
					<Button
						variant="outline"
						size="sm"
						disabled={isReadOnly || isSaving}
						onclick={() => commitSave('version')}
						class="w-full"
						data-testid="editor-save-version-btn"
					>
						Save New Version (.umh-versions Backup)
					</Button>
					{#if isReadOnly}
						<p class="text-[11px] text-amber-300">
							Editing disabled: this storage root is Read-Only or write-protected.
						</p>
					{/if}
				</div>

				<!-- VFS Revision History -->
				{#if versions.length > 0}
					<div class="space-y-1.5 border-t border-edge pt-3" data-testid="editor-versions-list">
						<div class="font-semibold text-ink uppercase tracking-wider text-[11px]">
							Archived Revisions ({versions.length})
						</div>
						{#each versions as v (v.version_timestamp_ms)}
							<div class="flex items-center justify-between gap-2 p-2 rounded-lg bg-surface border border-edge">
								<div class="min-w-0">
									<div class="text-ink font-medium truncate">
										{new Date(v.version_timestamp_ms).toLocaleTimeString()}
									</div>
									<div class="text-[10px] text-ink-muted">{Math.round(v.size_bytes / 1024)} KB</div>
								</div>
								<Button
									variant="ghost"
									size="sm"
									disabled={isReadOnly || isSaving}
									onclick={() => handleRestore(v.version_timestamp_ms)}
									data-testid="editor-restore-version-btn"
								>
									Revert
								</Button>
							</div>
						{/each}
					</div>
				{/if}
			</div>
		</div>
	</div>
</div>
