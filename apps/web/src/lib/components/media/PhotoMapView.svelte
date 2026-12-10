<script lang="ts">
	import { onMount } from 'svelte';
	import { mediaApi } from '../../api/media';
	import type { PhotoMapPin } from '../../types/media';
	import { clusterMapPins, type MapClusterItem } from '../../utils/photoTimelineLayout';
	import Button from '../Button.svelte';

	interface Props {
		pins: PhotoMapPin[];
		focusedPhotoId?: string | null;
		onSelectPhotoById: (photoId: string) => void;
	}

	let { pins, focusedPhotoId = null, onSelectPhotoById }: Props = $props();

	// Simplified continental & major island landmass rings ([lon, lat][]) for reliable offline base rendering
	const WORLD_POLYGONS: number[][][] = [
		[[-168, 66], [-140, 70], [-95, 72], [-55, 52], [-75, 25], [-85, 10], [-105, 19], [-124, 48], [-168, 66]], // N America
		[[-52, 60], [-20, 72], [-18, 82], [-65, 82], [-70, 72], [-52, 60]], // Greenland
		[[-80, 10], [-60, 10], [-35, -8], [-53, -34], [-68, -55], [-75, -45], [-81, -5], [-80, 10]], // S America
		[[-10, 36], [-9, 44], [2, 51], [10, 58], [30, 70], [60, 68], [60, 42], [28, 37], [12, 43], [-10, 36]], // Europe
		[[-6, 50], [-5, 58], [1, 58], [2, 51], [-6, 50]], // Great Britain
		[[-17, 15], [-6, 35], [32, 31], [43, 12], [51, 12], [40, -15], [20, -35], [12, -16], [8, 4], [-17, 15]], // Africa
		[[36, 42], [60, 68], [140, 71], [175, 65], [142, 48], [122, 36], [122, 24], [105, 10], [77, 8], [55, 24], [36, 42]], // Asia
		[[130, 31], [136, 34], [141, 38], [145, 44], [141, 45], [139, 36], [130, 31]], // Japan
		[[113, -22], [130, -12], [153, -26], [146, -39], [128, -32], [113, -22]], // Australia
		[[167, -46], [178, -37], [175, -41], [167, -46]] // New Zealand
	];

	let containerEl = $state<HTMLDivElement | null>(null);
	let canvasEl = $state<HTMLCanvasElement | null>(null);
	let viewWidth = $state(860);
	let viewHeight = $state(480);

	let centerLat = $state(24);
	let centerLon = $state(12);
	let zoom = $state(2);
	let selectedPin = $state<PhotoMapPin | null>(null);
	let isDragging = $state(false);
	let dragStart = $state<{ x: number; y: number; lat: number; lon: number } | null>(null);

	const clusters = $derived<MapClusterItem[]>(
		clusterMapPins(pins, zoom, viewWidth, viewHeight, centerLat, centerLon, 46)
	);

	function fitAllPins() {
		if (pins.length === 0) {
			centerLat = 24;
			centerLon = 12;
			zoom = 2;
			return;
		}
		if (pins.length === 1) {
			centerLat = pins[0].lat;
			centerLon = pins[0].lon;
			zoom = 6;
			selectedPin = pins[0];
			return;
		}
		let minLat = 90,
			maxLat = -90,
			minLon = 180,
			maxLon = -180;
		for (const p of pins) {
			minLat = Math.min(minLat, p.lat);
			maxLat = Math.max(maxLat, p.lat);
			minLon = Math.min(minLon, p.lon);
			maxLon = Math.max(maxLon, p.lon);
		}
		centerLat = (minLat + maxLat) / 2;
		centerLon = (minLon + maxLon) / 2;
		const span = Math.max(maxLat - minLat, (maxLon - minLon) * 0.65, 1);
		zoom = Math.max(1.5, Math.min(10, Math.floor(8 - Math.log2(span))));
	}

	function drawMap() {
		if (!canvasEl) return;
		const ctx = canvasEl.getContext('2d');
		if (!ctx) return;

		const dpr = window.devicePixelRatio || 1;
		canvasEl.width = Math.max(1, Math.floor(viewWidth * dpr));
		canvasEl.height = Math.max(1, Math.floor(viewHeight * dpr));
		ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

		const bodyBg = getComputedStyle(document.body).backgroundColor || '';
		const rgbMatch = bodyBg.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
		const lum = rgbMatch
			? (Number(rgbMatch[1]) * 0.299 + Number(rgbMatch[2]) * 0.587 + Number(rgbMatch[3]) * 0.114)
			: 18;
		const isLightTheme = lum > 140;

		const oceanBg = isLightTheme ? '#dce8f5' : '#09111e';
		const landFill = isLightTheme ? '#f8fafc' : '#1e293b';
		const landStroke = isLightTheme ? '#94a3b8' : '#475569';
		const gridStroke = isLightTheme ? '#cbd5e1' : 'rgba(148,163,184,0.22)';
		const textCol = isLightTheme ? '#475569' : '#94a3b8';

		ctx.fillStyle = oceanBg;
		ctx.fillRect(0, 0, viewWidth, viewHeight);

		const worldSize = 256 * Math.pow(2, zoom);
		const toPxX = (lon: number) => viewWidth / 2 + ((lon - centerLon) / 360) * worldSize;
		const mercY = (lat: number) => {
			const c = Math.max(-85, Math.min(85, lat));
			const rad = (c * Math.PI) / 180;
			return worldSize / 2 - (worldSize * Math.log(Math.tan(Math.PI / 4 + rad / 2))) / (2 * Math.PI);
		};
		const cy = mercY(centerLat);
		const toPxY = (lat: number) => viewHeight / 2 + (mercY(lat) - cy);

		// Graticule grid
		ctx.strokeStyle = gridStroke;
		ctx.lineWidth = 1;
		ctx.globalAlpha = 0.35;
		for (let lon = -180; lon <= 180; lon += 30) {
			const x = toPxX(lon);
			ctx.beginPath();
			ctx.moveTo(x, 0);
			ctx.lineTo(x, viewHeight);
			ctx.stroke();
		}
		for (let lat = -60; lat <= 75; lat += 30) {
			const y = toPxY(lat);
			ctx.beginPath();
			ctx.moveTo(0, y);
			ctx.lineTo(viewWidth, y);
			ctx.stroke();
		}

		// Simplified continental landmasses
		ctx.globalAlpha = 0.94;
		ctx.fillStyle = landFill;
		ctx.strokeStyle = landStroke;
		ctx.lineWidth = 1.4;
		for (const poly of WORLD_POLYGONS) {
			ctx.beginPath();
			poly.forEach(([lon, lat], idx) => {
				const x = toPxX(lon);
				const y = toPxY(lat);
				if (idx === 0) ctx.moveTo(x, y);
				else ctx.lineTo(x, y);
			});
			ctx.closePath();
			ctx.fill();
			ctx.stroke();
		}

		ctx.globalAlpha = 0.7;
		ctx.fillStyle = textCol;
		ctx.font = '11px system-ui, sans-serif';
		ctx.fillText(`Mercator Projection · Zoom ${zoom.toFixed(1)}x`, 12, viewHeight - 12);
	}

	$effect(() => {
		if (focusedPhotoId) {
			const hit = pins.find((p) => p.id === focusedPhotoId);
			if (hit) {
				centerLat = hit.lat;
				centerLon = hit.lon;
				zoom = Math.max(zoom, 6);
				selectedPin = hit;
			}
		}
	});

	$effect(() => {
		// Redraw whenever projection parameters or container bounds change
		void viewWidth;
		void viewHeight;
		void zoom;
		void centerLat;
		void centerLon;
		drawMap();
	});

	onMount(() => {
		if (pins.length > 0 && !focusedPhotoId) {
			fitAllPins();
		}
		if (!containerEl) return;
		const measure = () => {
			if (!containerEl) return;
			viewWidth = containerEl.clientWidth || 860;
			viewHeight = containerEl.clientHeight || 480;
		};
		measure();
		const ro = new ResizeObserver(measure);
		ro.observe(containerEl);
		return () => ro.disconnect();
	});

	function handleWheel(e: WheelEvent) {
		e.preventDefault();
		const delta = e.deltaY < 0 ? 0.5 : -0.5;
		zoom = Math.max(1, Math.min(14, zoom + delta));
	}

	function handlePointerDown(e: PointerEvent) {
		if ((e.target as HTMLElement)?.closest('button')) return;
		isDragging = true;
		dragStart = { x: e.clientX, y: e.clientY, lat: centerLat, lon: centerLon };
	}

	function handlePointerMove(e: PointerEvent) {
		if (!isDragging || !dragStart) return;
		const worldSize = 256 * Math.pow(2, zoom);
		const dx = e.clientX - dragStart.x;
		const dy = e.clientY - dragStart.y;
		const lonDelta = (dx / worldSize) * 360;
		const latScale = (180 / worldSize) * Math.cos((dragStart.lat * Math.PI) / 180);
		centerLon = Math.max(-180, Math.min(180, dragStart.lon - lonDelta));
		centerLat = Math.max(-80, Math.min(80, dragStart.lat + dy * latScale));
	}

	function handlePointerUp() {
		isDragging = false;
		dragStart = null;
	}
</script>

<div
	bind:this={containerEl}
	role="application"
	aria-label="Interactive photo map"
	onwheel={handleWheel}
	onpointerdown={handlePointerDown}
	onpointermove={handlePointerMove}
	onpointerup={handlePointerUp}
	onpointerleave={handlePointerUp}
	class="relative w-full h-[64vh] min-h-[420px] rounded-2xl border border-edge bg-surface-inset overflow-hidden select-none cursor-grab active:cursor-grabbing"
	data-testid="photo-map-root"
>
	<canvas bind:this={canvasEl} class="block w-full h-full"></canvas>

	<!-- Top controls -->
	<div class="absolute top-3 left-3 right-3 flex items-center justify-between gap-2 pointer-events-none">
		<div class="pointer-events-auto px-3 py-1.5 rounded-xl bg-surface/90 backdrop-blur border border-edge text-xs text-ink">
			<strong>{pins.length}</strong> geotagged photo{pins.length === 1 ? '' : 's'}
			· {clusters.length} map marker{clusters.length === 1 ? '' : 's'}
		</div>
		<div class="pointer-events-auto flex items-center gap-1.5 bg-surface/90 backdrop-blur border border-edge rounded-xl p-1">
			<button
				type="button"
				onclick={() => (zoom = Math.min(14, zoom + 1))}
				class="px-2.5 py-1 rounded-lg text-xs font-bold text-ink hover:bg-surface-inset"
				aria-label="Zoom in map"
			>
				+
			</button>
			<button
				type="button"
				onclick={() => (zoom = Math.max(1, zoom - 1))}
				class="px-2.5 py-1 rounded-lg text-xs font-bold text-ink hover:bg-surface-inset"
				aria-label="Zoom out map"
			>
				-
			</button>
			<button
				type="button"
				onclick={fitAllPins}
				class="px-2.5 py-1 rounded-lg text-xs font-medium text-accent hover:bg-surface-inset"
			>
				Fit Pins
			</button>
		</div>
	</div>

	<!-- Rendered markers (clusters + individual pins) -->
	{#each clusters as item, idx (item.kind === 'cluster' ? `c-${idx}-${item.count}` : item.pin.id)}
		{#if item.kind === 'cluster'}
			<button
				type="button"
				onclick={() => {
					centerLat = item.lat;
					centerLon = item.lon;
					zoom = Math.min(12, zoom + 2.5);
				}}
				data-testid="photo-map-cluster"
				style="left: {item.px}px; top: {item.py}px; transform: translate(-50%, -50%);"
				class="absolute z-10 w-9 h-9 rounded-full bg-accent text-accent-ink border-2 border-white/80 shadow-lg text-xs font-bold flex items-center justify-center hover:scale-110 transition-transform"
				aria-label="Cluster of {item.count} photos"
			>
				{item.count}
			</button>
		{:else}
			{@const isSel = selectedPin?.id === item.pin.id}
			<button
				type="button"
				onclick={() => (selectedPin = item.pin)}
				data-testid="photo-map-pin"
				style="left: {item.px}px; top: {item.py}px; transform: translate(-50%, -100%);"
				class="absolute z-10 px-2 py-1 rounded-full border shadow-md text-[11px] font-semibold flex items-center gap-1 transition-transform hover:scale-110 {isSel
					? 'bg-accent text-accent-ink border-white z-20 scale-110'
					: 'bg-surface/95 text-ink border-accent/60'}"
				aria-label="Photo pin {item.pin.title}"
			>
				<span class="w-2 h-2 rounded-full {isSel ? 'bg-accent-ink' : 'bg-emerald-400'}"></span>
				<span class="max-w-[110px] truncate">{item.pin.title}</span>
			</button>
		{/if}
	{/each}

	{#if pins.length === 0}
		<div class="absolute inset-0 flex items-center justify-center pointer-events-none">
			<div class="px-5 py-4 rounded-2xl bg-surface/90 border border-edge text-center max-w-sm">
				<div class="text-sm font-semibold text-ink">No GPS-tagged photos indexed yet</div>
				<div class="text-xs text-ink-muted mt-1">
					Scan photos containing EXIF GPS metadata to pin capture locations on the world map.
				</div>
			</div>
		</div>
	{/if}

	{#if selectedPin}
		<div
			class="absolute bottom-3 left-3 z-30 w-80 max-w-[calc(100%-1.5rem)] rounded-2xl bg-surface/95 backdrop-blur border border-edge shadow-2xl overflow-hidden"
			data-testid="photo-map-popup"
		>
			<div class="flex gap-3 p-3 items-center">
				<img
					src={mediaApi.getPhotoThumbnailUrl(selectedPin.id, 320)}
					alt={selectedPin.title}
					class="w-16 h-16 rounded-xl object-cover border border-edge shrink-0 bg-surface-inset"
				/>
				<div class="min-w-0 flex-1">
					<div class="text-xs font-bold text-ink truncate">{selectedPin.title}</div>
					<div class="text-[11px] text-ink-muted truncate mt-0.5">
						{selectedPin.lat.toFixed(4)}°, {selectedPin.lon.toFixed(4)}°
						{#if selectedPin.altitude_m != null}
							· {Math.round(selectedPin.altitude_m)}m
						{/if}
					</div>
					{#if selectedPin.camera_make || selectedPin.camera_model}
						<div class="text-[11px] text-ink-muted truncate">
							{selectedPin.camera_make ?? ''} {selectedPin.camera_model ?? ''}
						</div>
					{/if}
				</div>
			</div>
			<div class="flex items-center justify-between gap-2 px-3 py-2 border-t border-edge bg-surface-inset">
				<Button
					variant="primary"
					size="sm"
					onclick={() => {
						if (selectedPin) onSelectPhotoById(selectedPin.id);
					}}
				>
					Open EXIF & Preview
				</Button>
				<button
					type="button"
					onclick={() => (selectedPin = null)}
					class="text-xs text-ink-muted hover:text-ink px-2 py-1"
				>
					Dismiss
				</button>
			</div>
		</div>
	{/if}
</div>
