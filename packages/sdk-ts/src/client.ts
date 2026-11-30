/**
 * Universal Media Hub (UMH) — Official TypeScript Client SDK
 * Governed by: ADR-001, ADR-003, NFR-SEC-001
 */

import type {
  AuthTokens,
  ClientConfig,
  DirectoryListing,
  EnrolledDevice,
  HealthStatus,
  LivenessStatus,
  Movie,
  PaginatedResponse,
  PairingChallenge,
  PlaybackDecision,
  ReadinessStatus,
  Series,
  StorageRoot,
  StreamingSession,
  SystemInfo,
  UserAccount,
} from "./types.js";

export class UniversalMediaHubClient {
  private baseUrl: string;
  private token?: string;
  private refreshTokenValue?: string;
  private deviceId?: string;
  private timeoutMs: number;
  private fetchFn: typeof fetch;
  private onTokenRefresh?: (tokens: AuthTokens) => void;

  constructor(config: ClientConfig) {
    this.baseUrl = config.baseUrl.replace(/\/+$/, "");
    this.token = config.token;
    this.refreshTokenValue = config.refreshToken;
    this.deviceId = config.deviceId;
    this.timeoutMs = config.timeoutMs ?? 30000;
    this.onTokenRefresh = config.onTokenRefresh;
    this.fetchFn = config.fetchFn ?? globalThis.fetch.bind(globalThis);
  }

  public setToken(token?: string): void {
    this.token = token;
  }

  public setRefreshToken(refreshToken?: string): void {
    this.refreshTokenValue = refreshToken;
  }

  private async request<T>(
    path: string,
    options: RequestInit = {},
    retryAuth = true
  ): Promise<T> {
    const url = `${this.baseUrl}${path}`;
    const headers = new Headers(options.headers);

    if (!headers.has("Content-Type") && !(options.body instanceof FormData)) {
      headers.set("Content-Type", "application/json");
    }

    if (this.token && !headers.has("Authorization")) {
      headers.set("Authorization", `Bearer ${this.token}`);
    }

    if (this.deviceId && !headers.has("X-UMH-Device-ID")) {
      headers.set("X-UMH-Device-ID", this.deviceId);
    }

    const controller = new AbortController();
    const timeoutId = setTimeout(() => controller.abort(), this.timeoutMs);

    try {
      const response = await this.fetchFn(url, {
        ...options,
        headers,
        signal: controller.signal,
      });

      if (response.status === 401 && retryAuth && this.refreshTokenValue) {
        const refreshed = await this.auth.refresh(this.refreshTokenValue);
        this.token = refreshed.access_token;
        this.refreshTokenValue = refreshed.refresh_token;
        if (this.onTokenRefresh) {
          this.onTokenRefresh(refreshed);
        }
        return this.request<T>(path, options, false);
      }

      if (!response.ok) {
        const errorText = await response.text();
        throw new Error(
          `UMH API Error [${response.status} ${response.statusText}]: ${errorText}`
        );
      }

      const contentType = response.headers.get("Content-Type") || "";
      if (contentType.includes("application/json")) {
        return (await response.json()) as T;
      }
      return (await response.text()) as unknown as T;
    } finally {
      clearTimeout(timeoutId);
    }
  }

  // ---------------------------------------------------------------------------
  // Subsystems
  // ---------------------------------------------------------------------------

  public readonly health = {
    status: (): Promise<HealthStatus> => this.request<HealthStatus>("/health"),
    liveness: (): Promise<LivenessStatus> =>
      this.request<LivenessStatus>("/health/liveness"),
    readiness: (): Promise<ReadinessStatus> =>
      this.request<ReadinessStatus>("/health/readiness"),
  };

  public readonly system = {
    info: (): Promise<SystemInfo> =>
      this.request<SystemInfo>("/api/v1/system/info"),
    ping: async (): Promise<{ pong: boolean; rtt_ms: number }> => {
      const start = Date.now();
      const res = await this.request<{ pong: boolean }>("/api/v1/system/ping");
      return { pong: res.pong, rtt_ms: Date.now() - start };
    },
  };

  public readonly auth = {
    bootstrap: (credentials: { username: string; password: string; token?: string }) =>
      this.request<AuthTokens>("/api/v1/auth/bootstrap", {
        method: "POST",
        body: JSON.stringify(credentials),
      }),
    login: async (credentials: { username: string; password: string }) => {
      const tokens = await this.request<AuthTokens>("/api/v1/auth/login", {
        method: "POST",
        body: JSON.stringify(credentials),
      });
      this.token = tokens.access_token;
      this.refreshTokenValue = tokens.refresh_token;
      return tokens;
    },
    refresh: (refreshToken: string) =>
      this.request<AuthTokens>("/api/v1/auth/refresh", {
        method: "POST",
        body: JSON.stringify({ refresh_token: refreshToken }),
      }),
    logout: async () => {
      await this.request<void>("/api/v1/auth/logout", { method: "POST" });
      this.token = undefined;
      this.refreshTokenValue = undefined;
    },
    me: () => this.request<UserAccount>("/api/v1/auth/me"),
  };

  public readonly media = {
    movies: (query: { page?: number; pageSize?: number; genre?: string; search?: string } = {}) => {
      const params = new URLSearchParams();
      if (query.page) params.set("page", query.page.toString());
      if (query.pageSize) params.set("page_size", query.pageSize.toString());
      if (query.genre) params.set("genre", query.genre);
      if (query.search) params.set("search", query.search);
      return this.request<PaginatedResponse<Movie>>(`/api/v1/media/movies?${params.toString()}`);
    },
    movie: (id: string) => this.request<Movie>(`/api/v1/media/movies/${id}`),
    series: (query: { page?: number; pageSize?: number } = {}) => {
      const params = new URLSearchParams();
      if (query.page) params.set("page", query.page.toString());
      if (query.pageSize) params.set("page_size", query.pageSize.toString());
      return this.request<PaginatedResponse<Series>>(`/api/v1/media/series?${params.toString()}`);
    },
    search: (q: string) => this.request<{ movies: Movie[]; series: Series[] }>(`/api/v1/media/search?q=${encodeURIComponent(q)}`),
    continueWatching: () => this.request<Movie[]>("/api/v1/media/continue-watching"),
    recordProgress: (progress: { media_id: string; position_secs: number; duration_secs: number }) =>
      this.request<{ updated: boolean }>("/api/v1/media/progress", {
        method: "POST",
        body: JSON.stringify(progress),
      }),
  };

  public readonly streaming = {
    decision: (payload: { media_id: string; version_id: string; client_profile: Record<string, unknown> }) =>
      this.request<PlaybackDecision>("/api/v1/streaming/decision", {
        method: "POST",
        body: JSON.stringify(payload),
      }),
    startSession: (payload: { media_id: string; version_id: string; resume_position_secs?: number }) =>
      this.request<StreamingSession>("/api/v1/streaming/session/start", {
        method: "POST",
        body: JSON.stringify(payload),
      }),
    heartbeat: (sessionId: string, positionSecs: number, isPaused = false) =>
      this.request<{ acknowledged: boolean }>(`/api/v1/streaming/session/${sessionId}/heartbeat`, {
        method: "POST",
        body: JSON.stringify({ position_secs: positionSecs, is_paused: isPaused }),
      }),
    stopSession: (sessionId: string) =>
      this.request<{ stopped: boolean }>(`/api/v1/streaming/session/${sessionId}/stop`, {
        method: "POST",
      }),
  };

  public readonly files = {
    browse: (virtualPath = "/") =>
      this.request<DirectoryListing>(`/api/v1/files/browse?path=${encodeURIComponent(virtualPath)}`),
    mkdir: (virtualPath: string) =>
      this.request<{ created: boolean }>("/api/v1/files/mkdir", {
        method: "POST",
        body: JSON.stringify({ path: virtualPath }),
      }),
    delete: (virtualPath: string) =>
      this.request<{ deleted: boolean }>(`/api/v1/files/delete?path=${encodeURIComponent(virtualPath)}`, {
        method: "DELETE",
      }),
  };

  public readonly storage = {
    roots: () => this.request<StorageRoot[]>("/api/v1/storage/roots"),
    enroll: (payload: { path: string; label: string }) =>
      this.request<StorageRoot>("/api/v1/storage/roots", {
        method: "POST",
        body: JSON.stringify(payload),
      }),
    dashboard: () => this.request<Record<string, unknown>>("/api/v1/storage/governance/dashboard"),
  };

  public readonly pairing = {
    initiate: () => this.request<PairingChallenge>("/api/v1/pairing/initiate", { method: "POST" }),
    verify: (challengeId: string, shortCode: string) =>
      this.request<{ verified: boolean; approval_token?: string }>("/api/v1/pairing/verify", {
        method: "POST",
        body: JSON.stringify({ challenge_id: challengeId, short_code: shortCode }),
      }),
    redeem: (approvalToken: string, deviceName: string) =>
      this.request<{ device_id: string; auth_tokens: AuthTokens }>("/api/v1/pairing/redeem", {
        method: "POST",
        body: JSON.stringify({ approval_token: approvalToken, device_name: deviceName }),
      }),
    devices: () => this.request<EnrolledDevice[]>("/api/v1/pairing/devices"),
    revokeDevice: (deviceId: string) =>
      this.request<{ revoked: boolean }>(`/api/v1/pairing/devices/${deviceId}`, {
        method: "DELETE",
      }),
  };
}
