/**
 * Reactive Svelte 5 store for LAN Cast Discovery, Remote Playback Handover & Cross-Device WebSocket Sync (`FR-NET-003`, `FR-CAST-001`, `FR-CAST-002`).
 */

import { castingApi } from '../api/casting';
import { wsClient } from '../api/ws';
import { toast } from './toast.svelte';
import type {
	CastControlRequest,
	CastSessionState,
	CastTarget,
	HandoverCastRequest,
	RegisterCastTargetRequest
} from '../types/casting';

export class CastStore {
	targets = $state<CastTarget[]>([]);
	selectedTargetId = $state<string | null>(null);
	activeCastSession = $state<CastSessionState | null>(null);
	isPickerOpen = $state<boolean>(false);
	isScanning = $state<boolean>(false);
	isRegistering = $state<boolean>(false);
	isHandingOver = $state<boolean>(false);
	isControlling = $state<boolean>(false);
	lastScanDurationMs = $state<number | null>(null);
	scannedProtocols = $state<string[]>([]);
	error = $state<string | null>(null);

	private wsUnsub: (() => void) | null = null;
	private tickTimer: ReturnType<typeof setInterval> | null = null;

	selectedTarget = $derived<CastTarget | null>(
		this.targets.find((t) => t.id === this.selectedTargetId) ?? null
	);

	isCastingActive = $derived<boolean>(
		this.activeCastSession !== null && this.activeCastSession.playback_state !== 'Stopped'
	);

	constructor() {
		this.ensureSyncSubscription();
	}

	isCastingMedia(mediaId: string | null): boolean {
		return (
			mediaId !== null &&
			this.activeCastSession !== null &&
			this.activeCastSession.playback_state !== 'Stopped' &&
			this.activeCastSession.media_id === mediaId
		);
	}

	ensureSyncSubscription(): void {
		if (this.wsUnsub) return;
		this.wsUnsub = wsClient.subscribe<CastSessionState>('cast:*', (payload) => {
			this.applyRemoteSessionEvent(payload);
		});
	}

	applyRemoteSessionEvent(payload: CastSessionState | null | undefined): void {
		if (!payload || !payload.cast_session_id) return;
		if (payload.playback_state === 'Stopped') {
			if (this.activeCastSession?.cast_session_id === payload.cast_session_id) {
				this.activeCastSession = null;
				this.stopPositionTicker();
			}
			return;
		}
		this.activeCastSession = payload;
		this.selectedTargetId = payload.target_id;
		this.syncPositionTicker();
	}

	private syncPositionTicker(): void {
		if (this.activeCastSession && this.activeCastSession.playback_state === 'Playing') {
			if (!this.tickTimer) {
				this.tickTimer = setInterval(() => {
					const s = this.activeCastSession;
					if (!s || s.playback_state !== 'Playing') return;
					const nextPos = s.position_secs + 1;
					const maxPos = s.duration_secs > 0 ? s.duration_secs : nextPos;
					this.activeCastSession = {
						...s,
						position_secs: Math.min(nextPos, maxPos)
					};
				}, 1000);
			}
		} else {
			this.stopPositionTicker();
		}
	}

	private stopPositionTicker(): void {
		if (this.tickTimer) {
			clearInterval(this.tickTimer);
			this.tickTimer = null;
		}
	}

	openPicker(triggerScan = true): void {
		this.ensureSyncSubscription();
		this.isPickerOpen = true;
		this.error = null;
		if (triggerScan) {
			void this.scanLan();
		} else {
			void this.refreshTargets();
		}
		void this.refreshSessions();
	}

	closePicker(): void {
		this.isPickerOpen = false;
	}

	async refreshTargets(): Promise<void> {
		try {
			this.targets = await castingApi.listTargets();
		} catch (err) {
			this.error = err instanceof Error ? err.message : 'Failed to load cast targets';
		}
	}

	async refreshSessions(): Promise<void> {
		try {
			const list = await castingApi.listCastSessions();
			const active = list.find((s) => s.playback_state !== 'Stopped') ?? null;
			this.activeCastSession = active;
			if (active) {
				this.selectedTargetId = active.target_id;
			}
			this.syncPositionTicker();
		} catch {
			// Ignore silent refresh error
		}
	}

	async scanLan(timeoutMs = 650): Promise<void> {
		if (this.isScanning) return;
		this.isScanning = true;
		this.error = null;
		try {
			const res = await castingApi.discoverLan(timeoutMs);
			this.targets = res.targets;
			this.scannedProtocols = res.scanned_protocols;
			this.lastScanDurationMs = res.scan_duration_ms;
		} catch (err) {
			this.error = err instanceof Error ? err.message : 'LAN Cast discovery failed';
			toast.error(this.error);
		} finally {
			this.isScanning = false;
		}
	}

	selectTarget(id: string | null): void {
		this.selectedTargetId = id;
		if (id) {
			const target = this.targets.find((t) => t.id === id);
			if (target) {
				toast.success(`Selected cast target: ${target.name} (${target.host})`);
			}
		} else {
			toast.info('Cleared active cast target selection');
		}
	}

	async registerManualTarget(req: RegisterCastTargetRequest): Promise<CastTarget | null> {
		this.isRegistering = true;
		this.error = null;
		try {
			const created = await castingApi.registerManualTarget(req);
			const others = this.targets.filter((t) => t.id !== created.id);
			this.targets = [created, ...others].sort((a, b) =>
				a.name.toLowerCase().localeCompare(b.name.toLowerCase())
			);
			this.selectedTargetId = created.id;
			toast.success(`Added TV / Cast target: ${created.name}`);
			return created;
		} catch (err) {
			this.error = err instanceof Error ? err.message : 'Failed to register cast target';
			toast.error(this.error);
			return null;
		} finally {
			this.isRegistering = false;
		}
	}

	async removeTarget(id: string): Promise<void> {
		try {
			await castingApi.removeTarget(id);
			this.targets = this.targets.filter((t) => t.id !== id);
			if (this.selectedTargetId === id) {
				this.selectedTargetId = null;
			}
			toast.info('Removed cast target');
		} catch (err) {
			const msg = err instanceof Error ? err.message : 'Failed to remove cast target';
			toast.error(msg);
		}
	}

	async handoverPlayback(req: HandoverCastRequest): Promise<CastSessionState | null> {
		this.ensureSyncSubscription();
		this.isHandingOver = true;
		this.error = null;
		try {
			const origin =
				req.host_base_url ??
				(typeof window !== 'undefined' ? window.location.origin : 'http://127.0.0.1:8080');
			const session = await castingApi.handoverPlayback({
				...req,
				host_base_url: origin
			});
			this.activeCastSession = session;
			this.selectedTargetId = session.target_id;
			this.syncPositionTicker();
			toast.success(`Handed playback to ${session.target_name}`);
			return session;
		} catch (err) {
			this.error = err instanceof Error ? err.message : 'Failed to hand off playback';
			toast.error(this.error);
			return null;
		} finally {
			this.isHandingOver = false;
		}
	}

	async controlSession(req: CastControlRequest): Promise<CastSessionState | null> {
		const current = this.activeCastSession;
		if (!current) return null;
		this.isControlling = true;
		try {
			const updated = await castingApi.controlCastSession(current.cast_session_id, req);
			this.applyRemoteSessionEvent(updated);
			return updated;
		} catch (err) {
			this.error = err instanceof Error ? err.message : 'Remote cast control failed';
			toast.error(this.error);
			return null;
		} finally {
			this.isControlling = false;
		}
	}

	async togglePlayPause(): Promise<void> {
		await this.controlSession({ command: 'toggle_play_pause' });
	}

	async seekTo(positionSecs: number): Promise<void> {
		await this.controlSession({ command: 'seek', position_secs: Math.max(0, positionSecs) });
	}

	async skipBy(deltaSecs: number): Promise<void> {
		const pos = this.activeCastSession?.position_secs ?? 0;
		await this.seekTo(pos + deltaSecs);
	}

	async setVolume(volume: number): Promise<void> {
		await this.controlSession({
			command: 'set_volume',
			volume: Math.min(Math.max(volume, 0), 1)
		});
	}

	async toggleMute(): Promise<void> {
		await this.controlSession({ command: 'toggle_mute' });
	}

	async stopSession(): Promise<CastSessionState | null> {
		const current = this.activeCastSession;
		if (!current) return null;
		try {
			const finalState = await castingApi.stopCastSession(current.cast_session_id);
			this.activeCastSession = null;
			this.stopPositionTicker();
			toast.info(`Stopped casting on ${current.target_name}`);
			return finalState;
		} catch (err) {
			const msg = err instanceof Error ? err.message : 'Failed to stop remote cast session';
			toast.error(msg);
			return null;
		}
	}
}

export const castStore = new CastStore();
