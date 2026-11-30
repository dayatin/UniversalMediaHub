/**
 * Universal Media Hub (UMH) — Official TypeScript SDK Types
 * Governed by: OpenAPI 3.1, UMH-ARCH-BASELINE-V1.0
 */

export type NodeRole = "PrimaryHub" | "StorageNode" | "Hybrid";

export type AccountRole = "SuperAdmin" | "HostAdmin" | "Member" | "Guest";

export type DecisionType =
  | "DirectPlay"
  | "DirectStream"
  | "AudioTranscode"
  | "FullTranscode"
  | "Prohibited";

export interface HealthStatus {
  status: "healthy" | "degraded";
  node_id: string;
  visual_fingerprint: string;
  node_role: NodeRole;
  version: string;
  uptime_secs: number;
  database: "connected" | "disconnected";
}

export interface LivenessStatus {
  status: "alive";
  node_id: string;
  uptime_secs: number;
  timestamp_ms: number;
}

export interface ReadinessStatus {
  status: "ready" | "not_ready";
  ready: boolean;
  node_id: string;
  role: string;
  checks: Record<string, string>;
  failure_reasons: string[];
}

export interface SystemInfo {
  name: string;
  version: string;
  os: string;
  arch: string;
  node_role: NodeRole;
  max_memory_mb: number;
  max_scratch_gb: number;
  uptime_secs: number;
  capabilities: {
    direct_play: boolean;
    hls_streaming: boolean;
    storage_studio: boolean;
    local_ai: boolean;
    relay_forwarding: boolean;
  };
}

export interface PingResult {
  pong: boolean;
  timestamp_ms: number;
  rtt_ms: number;
}

export interface AuthTokens {
  access_token: string;
  refresh_token: string;
  token_type: "Bearer";
  expires_in_secs: number;
}

export interface UserAccount {
  id: string;
  username: string;
  role: AccountRole;
  created_at: string;
}

export interface Movie {
  id: string;
  title: string;
  year?: number;
  overview?: string;
  poster_url?: string;
  duration_secs: number;
  genres: string[];
  rating?: number;
  versions: MediaVersion[];
}

export interface Series {
  id: string;
  title: string;
  overview?: string;
  poster_url?: string;
  seasons_count: number;
  episodes_count: number;
}

export interface Episode {
  id: string;
  series_id: string;
  season_number: number;
  episode_number: number;
  title: string;
  duration_secs: number;
}

export interface MediaVersion {
  id: string;
  label: string;
  resolution: string;
  video_codec: string;
  audio_codec: string;
  container: string;
  size_bytes: number;
  bitrate_kbps: number;
}

export interface PaginatedResponse<T> {
  items: T[];
  total_count: number;
  page: number;
  page_size: number;
}

export interface PlaybackDecision {
  decision_type: DecisionType;
  can_play: boolean;
  reason?: string;
  target_container?: string;
  target_video_codec?: string;
  target_audio_codec?: string;
}

export interface StreamingSession {
  session_id: string;
  stream_url: string;
  decision: DecisionType;
  current_position_secs: number;
  duration_secs: number;
}

export interface StorageRoot {
  id: string;
  path: string;
  label: string;
  is_accessible: boolean;
  used_bytes?: number;
  total_bytes?: number;
}

export interface DirectoryListing {
  path: string;
  entries: FileEntry[];
}

export interface FileEntry {
  name: string;
  path: string;
  is_directory: boolean;
  size_bytes: number;
  modified_at: number;
  blake3_hash?: string;
}

export interface PairingChallenge {
  challenge_id: string;
  short_code: string;
  qr_payload: string;
  expires_at_epoch: number;
}

export interface EnrolledDevice {
  device_id: string;
  fingerprint: string;
  device_name: string;
  enrolled_at: number;
  last_seen_at: number;
}

export interface ClientConfig {
  baseUrl: string;
  token?: string;
  refreshToken?: string;
  deviceId?: string;
  timeoutMs?: number;
  onTokenRefresh?: (tokens: AuthTokens) => void;
  fetchFn?: typeof fetch;
}
