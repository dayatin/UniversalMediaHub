/**
 * Real-Time WebSocket Client with Exponential Backoff, Topic Subscriptions, and Revocation Supervision.
 * Conforms to FR-HOST-002, FR-NET-003, NFR-SEC-003, ADR-011.
 */

import type { ClientMessage, ServerMessage, WsConnectionStatus } from '$lib/types/events';

type EventCallback<T = unknown> = (payload: T, message: ServerMessage<T>) => void;
type StatusCallback = (status: WsConnectionStatus) => void;

class WebSocketClient {
	private ws: WebSocket | null = null;
	private url: string;
	private token: string | null = null;
	private subscriptions = new Set<string>();
	private listeners = new Map<string, Set<EventCallback<any>>>();
	private statusListeners = new Set<StatusCallback>();

	private reconnectAttempts = 0;
	private maxReconnectAttempts = 10;
	private reconnectTimer: number | null = null;
	private pingTimer: number | null = null;
	private lastPingStart: number | null = null;

	private status: WsConnectionStatus = {
		state: 'disconnected',
		reconnectAttempts: 0,
		lastPingLatencyMs: null
	};

	constructor() {
		// Determine WebSocket protocol (ws: or wss:) based on current window location
		if (typeof window !== 'undefined') {
			const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
			this.url = `${protocol}//${window.location.host}/api/v1/ws`;
		} else {
			this.url = 'ws://127.0.0.1:8080/api/v1/ws';
		}
	}

	public setToken(token: string | null) {
		this.token = token;
		if (this.ws && this.ws.readyState === WebSocket.OPEN) {
			if (token) {
				this.send({ type: 'Authenticate', token });
			}
		}
	}

	/**
	 * Re-targets WebSocket connections when the Web UI connects from Cloudflare Pages
	 * (or another static host) to a remote UMH Hub API base URL.
	 */
	public setApiBaseUrl(apiBaseUrl: string) {
		const trimmed = apiBaseUrl.trim().replace(/\/+$/, '');
		let nextWsUrl: string;
		if (!trimmed) {
			if (typeof window !== 'undefined') {
				const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
				nextWsUrl = `${protocol}//${window.location.host}/api/v1/ws`;
			} else {
				nextWsUrl = 'ws://127.0.0.1:8080/api/v1/ws';
			}
		} else if (trimmed.startsWith('https://')) {
			nextWsUrl = `wss://${trimmed.slice('https://'.length)}/api/v1/ws`;
		} else if (trimmed.startsWith('http://')) {
			nextWsUrl = `ws://${trimmed.slice('http://'.length)}/api/v1/ws`;
		} else {
			nextWsUrl = `wss://${trimmed}/api/v1/ws`;
		}

		if (this.url !== nextWsUrl) {
			this.url = nextWsUrl;
			if (this.ws) {
				this.disconnect(false);
				this.connect();
			}
		}
	}

	public getStatus(): WsConnectionStatus {
		return { ...this.status };
	}

	public onStatusChange(callback: StatusCallback): () => void {
		this.statusListeners.add(callback);
		callback(this.getStatus());
		return () => {
			this.statusListeners.delete(callback);
		};
	}

	private updateStatus(partial: Partial<WsConnectionStatus>) {
		this.status = { ...this.status, ...partial };
		for (const listener of this.statusListeners) {
			listener(this.getStatus());
		}
	}

	public connect() {
		if (typeof window === 'undefined') return;
		if (this.ws && (this.ws.readyState === WebSocket.OPEN || this.ws.readyState === WebSocket.CONNECTING)) {
			return;
		}

		this.updateStatus({ state: 'connecting' });

		const connectUrl = this.token
			? `${this.url}?token=${encodeURIComponent(this.token)}`
			: this.url;

		try {
			this.ws = new WebSocket(connectUrl);
		} catch (err) {
			this.handleClose();
			return;
		}

		this.ws.onopen = () => {
			this.reconnectAttempts = 0;
			this.updateStatus({
				state: this.token ? 'authenticated' : 'connected',
				reconnectAttempts: 0
			});

			this.startHeartbeat();

			// Re-subscribe to all active topics
			for (const topic of this.subscriptions) {
				this.send({ type: 'Subscribe', topic });
			}
		};

		this.ws.onmessage = (event) => {
			this.handleMessage(event.data);
		};

		this.ws.onclose = (event) => {
			if (event.code === 4001 || event.reason === 'TOKEN_REVOKED') {
				this.updateStatus({ state: 'revoked' });
				this.disconnect(true);
				return;
			}
			this.handleClose();
		};

		this.ws.onerror = () => {
			// Handled by onclose
		};
	}

	public disconnect(permanent = false) {
		this.stopHeartbeat();
		if (this.reconnectTimer) {
			clearTimeout(this.reconnectTimer);
			this.reconnectTimer = null;
		}
		if (this.ws) {
			this.ws.onclose = null;
			this.ws.close();
			this.ws = null;
		}
		if (permanent) {
			this.subscriptions.clear();
		}
		this.updateStatus({ state: permanent ? 'revoked' : 'disconnected' });
	}

	private handleClose() {
		this.stopHeartbeat();
		this.ws = null;
		this.updateStatus({ state: 'disconnected' });

		if (this.reconnectAttempts < this.maxReconnectAttempts) {
			this.reconnectAttempts++;
			const delay = Math.min(1000 * Math.pow(2, this.reconnectAttempts - 1), 10000);
			this.updateStatus({ reconnectAttempts: this.reconnectAttempts });

			this.reconnectTimer = window.setTimeout(() => {
				this.connect();
			}, delay);
		}
	}

	private handleMessage(data: string) {
		let message: ServerMessage;
		try {
			message = JSON.parse(data);
		} catch {
			return;
		}

		switch (message.type) {
			case 'Pong':
				if (this.lastPingStart) {
					const latency = Math.round(performance.now() - this.lastPingStart);
					this.updateStatus({ lastPingLatencyMs: latency });
					this.lastPingStart = null;
				}
				break;

			case 'Authenticated':
				this.updateStatus({ state: 'authenticated' });
				break;

			case 'Error':
				if (message.error?.code === 'TOKEN_REVOKED') {
					this.updateStatus({ state: 'revoked' });
					this.disconnect(true);
				}
				break;

			case 'Event': {
				const envelope = message.data;
				const topic = envelope?.topic ?? message.topic;
				const payload = envelope ? envelope.payload : message.payload;
				if (topic) {
					this.dispatch(topic, payload, message);
				}
				break;
			}
		}
	}

	public subscribe<T = unknown>(topic: string, callback: EventCallback<T>): () => void {
		this.subscriptions.add(topic);

		if (!this.listeners.has(topic)) {
			this.listeners.set(topic, new Set());
		}
		this.listeners.get(topic)!.add(callback);

		if (this.ws && this.ws.readyState === WebSocket.OPEN) {
			this.send({ type: 'Subscribe', topic });
		}

		return () => {
			const set = this.listeners.get(topic);
			if (set) {
				set.delete(callback);
				if (set.size === 0) {
					this.listeners.delete(topic);
					this.subscriptions.delete(topic);
					if (this.ws && this.ws.readyState === WebSocket.OPEN) {
						this.send({ type: 'Unsubscribe', topic });
					}
				}
			}
		};
	}

	private dispatch(topic: string, payload: unknown, message: ServerMessage) {
		// Exact topic match
		const exact = this.listeners.get(topic);
		if (exact) {
			for (const cb of exact) {
				cb(payload, message);
			}
		}

		// Pattern wildcard match (e.g. topic "media:item_123" matches listener "media:*")
		for (const [key, set] of this.listeners.entries()) {
			if (key.endsWith('*')) {
				const prefix = key.slice(0, -1);
				if (topic.startsWith(prefix)) {
					for (const cb of set) {
						cb(payload, message);
					}
				}
			}
		}
	}

	public send(message: ClientMessage) {
		if (!this.ws || this.ws.readyState !== WebSocket.OPEN) return;

		// Translate UI client message into Rust server `ClientMessage` schema (`action` + `data`)
		let wirePayload: Record<string, unknown>;
		switch (message.type) {
			case 'Authenticate':
				wirePayload = { action: 'Authenticate', data: { token: message.token ?? '' } };
				break;
			case 'Subscribe':
				wirePayload = {
					action: 'Subscribe',
					data: { topics: message.topics ?? (message.topic ? [message.topic] : []) }
				};
				break;
			case 'Unsubscribe':
				wirePayload = {
					action: 'Unsubscribe',
					data: { topics: message.topics ?? (message.topic ? [message.topic] : []) }
				};
				break;
			case 'Ping':
				wirePayload = { action: 'Ping', data: { nonce: null } };
				break;
			case 'PlaybackHeartbeat':
				wirePayload = {
					action: 'PlaybackHeartbeat',
					data: {
						session_id: message.session_id ?? '',
						position_secs: message.position_secs ?? 0,
						duration_secs: message.duration_secs ?? 0,
						is_paused: message.state === 'Paused'
					}
				};
				break;
		}
		this.ws.send(JSON.stringify(wirePayload));
	}

	public sendPlaybackHeartbeat(session_id: string, position_secs: number, duration_secs: number, state = 'Playing') {
		this.send({
			type: 'PlaybackHeartbeat',
			session_id,
			position_secs,
			duration_secs,
			state
		});
	}

	private startHeartbeat() {
		this.stopHeartbeat();
		this.pingTimer = window.setInterval(() => {
			if (this.ws && this.ws.readyState === WebSocket.OPEN) {
				this.lastPingStart = performance.now();
				this.send({ type: 'Ping' });
			}
		}, 30000);
	}

	private stopHeartbeat() {
		if (this.pingTimer) {
			clearInterval(this.pingTimer);
			this.pingTimer = null;
		}
	}
}

export const wsClient = new WebSocketClient();
