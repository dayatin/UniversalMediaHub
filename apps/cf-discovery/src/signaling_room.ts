/**
 * Opt-in Cloudflare Durable Object for WebRTC SDP/ICE signaling & ephemeral peer presence
 * (`Subphase 3.1.1`, `FR-CLOUD-001`).
 *
 * Strictly control-plane JSON only (<= 8 KiB per signal); NEVER proxies media bytes or acts as TURN.
 */

const MAX_SIGNAL_BYTES = 8192;
const SIGNAL_TTL_MS = 120_000; // 2 minutes
const PRESENCE_TTL_MS = 90_000; // 90 seconds
const MAX_QUEUED_SIGNALS = 64;

export interface QueuedSignal {
	id: string;
	from_device_id: string;
	to_device_id: string;
	envelope: Record<string, unknown>;
	created_at_ms: number;
}

export interface PeerPresenceEntry {
	device_id: string;
	node_name: string;
	active_tier?: string;
	last_seen_ms: number;
}

export class MeshSignalingRoom {
	private signals: QueuedSignal[] = [];
	private presence = new Map<string, PeerPresenceEntry>();

	private prune(nowMs: number): void {
		this.signals = this.signals.filter((s) => nowMs - s.created_at_ms <= SIGNAL_TTL_MS);
		for (const [id, entry] of this.presence.entries()) {
			if (nowMs - entry.last_seen_ms > PRESENCE_TTL_MS) {
				this.presence.delete(id);
			}
		}
	}

	async fetch(request: Request): Promise<Response> {
		const url = new URL(request.url);
		const nowMs = Date.now();
		this.prune(nowMs);

		if (request.method === 'POST' && url.pathname.endsWith('/signal')) {
			const contentType = request.headers.get('Content-Type') || '';
			if (!contentType.toLowerCase().includes('application/json')) {
				return new Response(
					JSON.stringify({
						error: {
							code: 'UNSUPPORTED_MEDIA_TYPE',
							message: 'Signaling room accepts JSON control envelopes only (zero media bytes).'
						}
					}),
					{ status: 415, headers: { 'Content-Type': 'application/json' } }
				);
			}
			const raw = await request.arrayBuffer();
			if (raw.byteLength > MAX_SIGNAL_BYTES) {
				return new Response(
					JSON.stringify({
						error: {
							code: 'PAYLOAD_TOO_LARGE',
							message: `Signaling envelope exceeds ${MAX_SIGNAL_BYTES} bytes.`
						}
					}),
					{ status: 413, headers: { 'Content-Type': 'application/json' } }
				);
			}

			let parsed: Record<string, unknown>;
			try {
				parsed = JSON.parse(new TextDecoder().decode(raw)) as Record<string, unknown>;
			} catch {
				return new Response(
					JSON.stringify({ error: { code: 'INVALID_JSON', message: 'Malformed signal JSON.' } }),
					{ status: 400, headers: { 'Content-Type': 'application/json' } }
				);
			}

			const fromId = typeof parsed.from_device_id === 'string' ? parsed.from_device_id.trim() : '';
			const toId = typeof parsed.to_device_id === 'string' ? parsed.to_device_id.trim() : '';
			if (!fromId || !toId) {
				return new Response(
					JSON.stringify({
						error: {
							code: 'INVALID_SIGNAL',
							message: 'from_device_id and to_device_id are required.'
						}
					}),
					{ status: 400, headers: { 'Content-Type': 'application/json' } }
				);
			}

			if (this.signals.length >= MAX_QUEUED_SIGNALS) {
				this.signals.shift();
			}
			const entry: QueuedSignal = {
				id: `sig_${nowMs}_${Math.random().toString(36).slice(2, 8)}`,
				from_device_id: fromId,
				to_device_id: toId,
				envelope: parsed,
				created_at_ms: nowMs
			};
			this.signals.push(entry);

			return new Response(JSON.stringify({ queued: true, signal_id: entry.id }), {
				status: 202,
				headers: { 'Content-Type': 'application/json' }
			});
		}

		if (request.method === 'GET' && url.pathname.endsWith('/signal')) {
			const targetId = url.searchParams.get('for_device')?.trim() || '';
			if (!targetId) {
				return new Response(
					JSON.stringify({
						error: { code: 'MISSING_DEVICE', message: 'for_device query param is required.' }
					}),
					{ status: 400, headers: { 'Content-Type': 'application/json' } }
				);
			}
			const delivered = this.signals.filter((s) => s.to_device_id === targetId);
			this.signals = this.signals.filter((s) => s.to_device_id !== targetId);
			return new Response(JSON.stringify({ signals: delivered }), {
				status: 200,
				headers: { 'Content-Type': 'application/json' }
			});
		}

		if (request.method === 'POST' && url.pathname.endsWith('/presence')) {
			let body: Record<string, unknown>;
			try {
				body = (await request.json()) as Record<string, unknown>;
			} catch {
				return new Response(
					JSON.stringify({ error: { code: 'INVALID_JSON', message: 'Malformed presence JSON.' } }),
					{ status: 400, headers: { 'Content-Type': 'application/json' } }
				);
			}
			const deviceId = typeof body.device_id === 'string' ? body.device_id.trim() : '';
			const nodeName = typeof body.node_name === 'string' ? body.node_name.trim() : 'UMH Node';
			if (!deviceId) {
				return new Response(
					JSON.stringify({ error: { code: 'INVALID_PRESENCE', message: 'device_id is required.' } }),
					{ status: 400, headers: { 'Content-Type': 'application/json' } }
				);
			}
			this.presence.set(deviceId, {
				device_id: deviceId,
				node_name: nodeName,
				active_tier: typeof body.active_tier === 'string' ? body.active_tier : undefined,
				last_seen_ms: nowMs
			});
			return new Response(
				JSON.stringify({ online: true, peers: Array.from(this.presence.values()) }),
				{ status: 200, headers: { 'Content-Type': 'application/json' } }
			);
		}

		if (request.method === 'GET' && url.pathname.endsWith('/presence')) {
			return new Response(JSON.stringify({ peers: Array.from(this.presence.values()) }), {
				status: 200,
				headers: { 'Content-Type': 'application/json' }
			});
		}

		return new Response(
			JSON.stringify({ error: { code: 'NOT_FOUND', message: 'Signaling room route not found.' } }),
			{ status: 404, headers: { 'Content-Type': 'application/json' } }
		);
	}
}
