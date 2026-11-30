/**
 * Universal Media Hub (UMH) — Real-Time WebSocket Hub Client
 * Governed by: ADR-011, FR-HOST-002
 */

export type WsEventHandler = (payload: unknown) => void;

export class UniversalMediaHubWs {
  private url: string;
  private token?: string;
  private ws: WebSocket | null = null;
  private isClosedExplicitly = false;
  private reconnectAttempts = 0;
  private maxReconnectAttempts = 10;
  private reconnectDelayMs = 1000;
  private listeners: Map<string, Set<WsEventHandler>> = new Map();

  constructor(baseUrl: string, token?: string) {
    const wsProto = baseUrl.startsWith("https") ? "wss" : "ws";
    const cleanHost = baseUrl.replace(/^https?:\/\//, "").replace(/\/+$/, "");
    this.url = `${wsProto}://${cleanHost}/api/v1/ws`;
    this.token = token;
  }

  public connect(): void {
    this.isClosedExplicitly = false;
    const authUrl = this.token ? `${this.url}?token=${encodeURIComponent(this.token)}` : this.url;

    try {
      this.ws = new WebSocket(authUrl);

      this.ws.onopen = () => {
        this.reconnectAttempts = 0;
        this.emit("open", { connected: true });
      };

      this.ws.onmessage = (event) => {
        try {
          const data = JSON.parse(event.data);
          const topic = data.topic || data.event || "message";
          this.emit(topic, data.payload ?? data);
        } catch {
          this.emit("raw", event.data);
        }
      };

      this.ws.onclose = () => {
        this.emit("close", { connected: false });
        if (!this.isClosedExplicitly && this.reconnectAttempts < this.maxReconnectAttempts) {
          const delay = this.reconnectDelayMs * Math.pow(1.5, this.reconnectAttempts);
          this.reconnectAttempts++;
          setTimeout(() => this.connect(), delay);
        }
      };

      this.ws.onerror = (err) => {
        this.emit("error", err);
      };
    } catch (e) {
      this.emit("error", e);
    }
  }

  public subscribe(topic: string, handler: WsEventHandler): () => void {
    if (!this.listeners.has(topic)) {
      this.listeners.set(topic, new Set());
    }
    this.listeners.get(topic)!.add(handler);

    if (this.ws?.readyState === WebSocket.OPEN) {
      this.ws.send(JSON.stringify({ action: "subscribe", topic }));
    }

    return () => {
      this.listeners.get(topic)?.delete(handler);
    };
  }

  public send(action: string, payload: unknown): void {
    if (this.ws?.readyState === WebSocket.OPEN) {
      this.ws.send(JSON.stringify({ action, payload }));
    }
  }

  public close(): void {
    this.isClosedExplicitly = true;
    this.ws?.close();
    this.ws = null;
  }

  private emit(event: string, payload: unknown): void {
    const handlers = this.listeners.get(event);
    if (handlers) {
      for (const h of handlers) {
        try {
          h(payload);
        } catch (e) {
          console.error(`Error in UMH WS event handler for [${event}]:`, e);
        }
      }
    }
  }
}
