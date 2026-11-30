"""
Universal Media Hub (UMH) — Python SDK Data Models
Governed by: OpenAPI 3.1, UMH-ARCH-BASELINE-V1.0
"""

from __future__ import annotations
from dataclasses import dataclass, field
from typing import Any, Dict, List, Optional


@dataclass
class HealthStatus:
    status: str
    node_id: str
    visual_fingerprint: str
    node_role: str
    version: str
    uptime_secs: int
    database: str

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> HealthStatus:
        return cls(
            status=data.get("status", "unknown"),
            node_id=data.get("node_id", ""),
            visual_fingerprint=data.get("visual_fingerprint", ""),
            node_role=data.get("node_role", "PrimaryHub"),
            version=data.get("version", "0.1.0"),
            uptime_secs=int(data.get("uptime_secs", 0)),
            database=data.get("database", "disconnected"),
        )


@dataclass
class LivenessStatus:
    status: str
    node_id: str
    uptime_secs: int
    timestamp_ms: int

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> LivenessStatus:
        return cls(
            status=data.get("status", "alive"),
            node_id=data.get("node_id", ""),
            uptime_secs=int(data.get("uptime_secs", 0)),
            timestamp_ms=int(data.get("timestamp_ms", 0)),
        )


@dataclass
class ReadinessStatus:
    status: str
    ready: boolean if "boolean" in globals() else bool
    node_id: str
    role: str
    checks: Dict[str, str] = field(default_factory=dict)
    failure_reasons: List[str] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> ReadinessStatus:
        return cls(
            status=data.get("status", "not_ready"),
            ready=bool(data.get("ready", False)),
            node_id=data.get("node_id", ""),
            role=data.get("role", "PrimaryHub"),
            checks=data.get("checks", {}),
            failure_reasons=data.get("failure_reasons", []),
        )


@dataclass
class SystemCapabilities:
    direct_play: bool
    hls_streaming: bool
    storage_studio: bool
    local_ai: bool
    relay_forwarding: bool

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> SystemCapabilities:
        return cls(
            direct_play=bool(data.get("direct_play", False)),
            hls_streaming=bool(data.get("hls_streaming", False)),
            storage_studio=bool(data.get("storage_studio", False)),
            local_ai=bool(data.get("local_ai", False)),
            relay_forwarding=bool(data.get("relay_forwarding", False)),
        )


@dataclass
class SystemInfo:
    name: str
    version: str
    os: str
    arch: str
    node_role: str
    max_memory_mb: int
    max_scratch_gb: int
    uptime_secs: int
    capabilities: SystemCapabilities

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> SystemInfo:
        return cls(
            name=data.get("name", "Universal Media Hub"),
            version=data.get("version", "0.1.0"),
            os=data.get("os", ""),
            arch=data.get("arch", ""),
            node_role=data.get("node_role", "PrimaryHub"),
            max_memory_mb=int(data.get("max_memory_mb", 1536)),
            max_scratch_gb=int(data.get("max_scratch_gb", 4)),
            uptime_secs=int(data.get("uptime_secs", 0)),
            capabilities=SystemCapabilities.from_dict(data.get("capabilities", {})),
        )


@dataclass
class AuthTokens:
    access_token: str
    refresh_token: str
    token_type: str
    expires_in_secs: int

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> AuthTokens:
        return cls(
            access_token=data.get("access_token", ""),
            refresh_token=data.get("refresh_token", ""),
            token_type=data.get("token_type", "Bearer"),
            expires_in_secs=int(data.get("expires_in_secs", 86400)),
        )


@dataclass
class UserAccount:
    id: str
    username: str
    role: str

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> UserAccount:
        return cls(
            id=data.get("id", ""),
            username=data.get("username", ""),
            role=data.get("role", "Member"),
        )


@dataclass
class Movie:
    id: str
    title: str
    duration_secs: int
    genres: List[str] = field(default_factory=list)
    year: Optional[int] = None
    overview: Optional[str] = None

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> Movie:
        return cls(
            id=data.get("id", ""),
            title=data.get("title", ""),
            duration_secs=int(data.get("duration_secs", 0)),
            genres=data.get("genres", []),
            year=data.get("year"),
            overview=data.get("overview"),
        )


@dataclass
class PlaybackDecision:
    decision_type: str
    can_play: bool
    reason: Optional[str] = None

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> PlaybackDecision:
        return cls(
            decision_type=data.get("decision_type", "Prohibited"),
            can_play=bool(data.get("can_play", False)),
            reason=data.get("reason"),
        )


@dataclass
class StreamingSession:
    session_id: str
    stream_url: str
    decision: str

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StreamingSession:
        return cls(
            session_id=data.get("session_id", ""),
            stream_url=data.get("stream_url", ""),
            decision=data.get("decision", ""),
        )


@dataclass
class StorageRoot:
    id: str
    path: str
    label: str
    is_accessible: bool

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StorageRoot:
        return cls(
            id=data.get("id", ""),
            path=data.get("path", ""),
            label=data.get("label", ""),
            is_accessible=bool(data.get("is_accessible", True)),
        )


@dataclass
class FileEntry:
    name: str
    path: str
    is_directory: bool
    size_bytes: int
    modified_at: int
    blake3_hash: Optional[str] = None

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> FileEntry:
        return cls(
            name=data.get("name", ""),
            path=data.get("path", ""),
            is_directory=bool(data.get("is_directory", False)),
            size_bytes=int(data.get("size_bytes", 0)),
            modified_at=int(data.get("modified_at", 0)),
            blake3_hash=data.get("blake3_hash"),
        )


@dataclass
class DirectoryListing:
    path: str
    entries: List[FileEntry] = field(default_factory=list)

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> DirectoryListing:
        raw_entries = data.get("entries", [])
        return cls(
            path=data.get("path", "/"),
            entries=[FileEntry.from_dict(e) for e in raw_entries],
        )


@dataclass
class PairingChallenge:
    challenge_id: str
    short_code: str
    qr_payload: str
    expires_at_epoch: int

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> PairingChallenge:
        return cls(
            challenge_id=data.get("challenge_id", ""),
            short_code=data.get("short_code", ""),
            qr_payload=data.get("qr_payload", ""),
            expires_at_epoch=int(data.get("expires_at_epoch", 0)),
        )
