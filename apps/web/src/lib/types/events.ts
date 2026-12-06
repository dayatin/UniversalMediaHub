/**
 * WebSocket Real-Time Message and Event Types.
 * Conforms to FR-HOST-002, FR-STR-002, FR-MED-007, FR-STM-007, FR-NET-003, NFR-SEC-003, ADR-011.
 */

export type ClientMessageType = 'Authenticate' | 'Subscribe' | 'Unsubscribe' | 'Ping' | 'PlaybackHeartbeat';
export type ServerMessageType = 'Authenticated' | 'Subscribed' | 'Unsubscribed' | 'Pong' | 'Event' | 'Error';

export interface ClientMessage {
	type: ClientMessageType;
	token?: string;
	topic?: string;
	topics?: string[];
	session_id?: string;
	position_secs?: number;
	duration_secs?: number;
	state?: string;
}

export interface ServerEventEnvelope<T = unknown> {
	topic: string;
	timestamp_ms?: number;
	type?: string;
	payload: T;
}

export interface ServerMessage<T = unknown> {
	type: ServerMessageType;
	topic?: string;
	event?: string;
	payload?: T;
	data?: ServerEventEnvelope<T>;
	timestamp?: string;
	error?: {
		code: string;
		message: string;
	};
}

export interface WsConnectionStatus {
	state: 'disconnected' | 'connecting' | 'connected' | 'authenticated' | 'revoked';
	reconnectAttempts: number;
	lastPingLatencyMs: number | null;
}
