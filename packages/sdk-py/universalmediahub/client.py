"""
Universal Media Hub (UMH) — Official Python Client SDK
Governed by: ADR-001, ADR-003, NFR-SEC-001, UMH-ARCH-BASELINE-V1.0
"""

from __future__ import annotations
import json
import time
import urllib.error
import urllib.parse
import urllib.request
from typing import Any, Dict, List, Optional

from universalmediahub.exceptions import UMHAuthError, UMHHttpError, UMHTimeoutError
from universalmediahub.models import (
    AuthTokens,
    DirectoryListing,
    HealthStatus,
    LivenessStatus,
    Movie,
    PairingChallenge,
    PlaybackDecision,
    ReadinessStatus,
    StorageRoot,
    StreamingSession,
    SystemInfo,
    UserAccount,
)


class UniversalMediaHubClient:
    """Synchronous client for Universal Media Hub REST API."""

    def __init__(
        self,
        base_url: str = "http://127.0.0.1:8080",
        token: Optional[str] = None,
        timeout_secs: float = 30.0,
    ) -> None:
        self.base_url = base_url.rstrip("/")
        self.token = token
        self.timeout_secs = timeout_secs

    def set_token(self, token: Optional[str]) -> None:
        """Updates the bearer authentication token."""
        self.token = token

    def _request(
        self,
        method: str,
        path: str,
        data: Optional[Dict[str, Any]] = None,
        raw_body: Optional[bytes] = None,
        content_type: str = "application/json",
    ) -> Any:
        url = f"{self.base_url}{path}"
        headers: Dict[str, str] = {
            "User-Agent": "universalmediahub-py/0.1.0",
        }

        body_bytes: Optional[bytes] = None
        if data is not None:
            body_bytes = json.dumps(data).encode("utf-8")
            headers["Content-Type"] = "application/json"
        elif raw_body is not None:
            body_bytes = raw_body
            headers["Content-Type"] = content_type

        if self.token:
            headers["Authorization"] = f"Bearer {self.token}"

        req = urllib.request.Request(url, data=body_bytes, headers=headers, method=method)

        try:
            with urllib.request.urlopen(req, timeout=self.timeout_secs) as resp:
                status = resp.status
                resp_bytes = resp.read()
                resp_ct = resp.headers.get("Content-Type", "")

                if "application/json" in resp_ct:
                    return json.loads(resp_bytes.decode("utf-8"))
                return resp_bytes.decode("utf-8", errors="replace")
        except urllib.error.HTTPError as e:
            err_body = e.read().decode("utf-8", errors="replace")
            parsed_err: dict = {}
            try:
                parsed_err = json.loads(err_body)
            except Exception:
                pass

            if e.code in (401, 403):
                raise UMHAuthError(e.code, f"Authentication failure: {err_body}", parsed_err) from e
            raise UMHHttpError(e.code, err_body, parsed_err) from e
        except urllib.error.URLError as e:
            if "timed out" in str(e.reason).lower():
                raise UMHTimeoutError(f"Request to {url} timed out after {self.timeout_secs}s") from e
            raise UMHHttpError(500, f"Connection failed: {e.reason}") from e

    # -------------------------------------------------------------------------
    # Health & Observability
    # -------------------------------------------------------------------------

    def health(self) -> HealthStatus:
        """Returns node operational health, role, and database connectivity."""
        data = self._request("GET", "/health")
        return HealthStatus.from_dict(data)

    def liveness(self) -> LivenessStatus:
        """Lightweight liveness probe for container schedulers."""
        data = self._request("GET", "/health/liveness")
        return LivenessStatus.from_dict(data)

    def readiness(self) -> ReadinessStatus:
        """Traffic readiness probe verifying database, diagnostics, and scratch quota."""
        data = self._request("GET", "/health/readiness")
        return ReadinessStatus.from_dict(data)

    def metrics(self) -> str:
        """Returns Prometheus text exposition format metrics."""
        return str(self._request("GET", "/metrics"))

    # -------------------------------------------------------------------------
    # System Diagnostics
    # -------------------------------------------------------------------------

    def system_info(self) -> SystemInfo:
        """Fetches host system capabilities, versions, and resource limits."""
        data = self._request("GET", "/api/v1/system/info")
        return SystemInfo.from_dict(data)

    def ping(self) -> Dict[str, Any]:
        """Sub-millisecond latency ping probe."""
        start = time.time()
        res = self._request("GET", "/api/v1/system/ping")
        rtt_ms = round((time.time() - start) * 1000.0, 2)
        res["rtt_ms"] = rtt_ms
        return res

    # -------------------------------------------------------------------------
    # Authentication & IAM
    # -------------------------------------------------------------------------

    def bootstrap(self, username: str, password: str, token: Optional[str] = None) -> AuthTokens:
        """Executes first-run SuperAdmin account initialization."""
        payload = {"username": username, "password": password}
        if token:
            payload["token"] = token
        data = self._request("POST", "/api/v1/auth/bootstrap", data=payload)
        tokens = AuthTokens.from_dict(data)
        self.set_token(tokens.access_token)
        return tokens

    def login(self, username: str, password: str) -> AuthTokens:
        """Authenticates user with username and password, storing access token."""
        data = self._request("POST", "/api/v1/auth/login", data={"username": username, "password": password})
        tokens = AuthTokens.from_dict(data)
        self.set_token(tokens.access_token)
        return tokens

    def refresh_tokens(self, refresh_token: str) -> AuthTokens:
        """Exchanges rotating refresh token for a fresh access token."""
        data = self._request("POST", "/api/v1/auth/refresh", data={"refresh_token": refresh_token})
        tokens = AuthTokens.from_dict(data)
        self.set_token(tokens.access_token)
        return tokens

    def logout(self) -> None:
        """Revokes the current session token."""
        self._request("POST", "/api/v1/auth/logout")
        self.token = None

    def me(self) -> UserAccount:
        """Returns current authenticated user account."""
        data = self._request("GET", "/api/v1/auth/me")
        return UserAccount.from_dict(data)

    # -------------------------------------------------------------------------
    # Media Catalog & Streaming
    # -------------------------------------------------------------------------

    def movies(self, page: int = 1, page_size: int = 50, genre: Optional[str] = None) -> Dict[str, Any]:
        """Lists catalog movies with pagination and optional genre filtering."""
        params = {"page": str(page), "page_size": str(page_size)}
        if genre:
            params["genre"] = genre
        query_str = urllib.parse.urlencode(params)
        data = self._request("GET", f"/api/v1/media/movies?{query_str}")
        return data

    def evaluate_playback_decision(
        self,
        media_id: str,
        version_id: str,
        client_profile: Dict[str, Any],
    ) -> PlaybackDecision:
        """Evaluates playback capability decision cascade for client profile."""
        payload = {
            "media_id": media_id,
            "version_id": version_id,
            "client_profile": client_profile,
        }
        data = self._request("POST", "/api/v1/streaming/decision", data=payload)
        return PlaybackDecision.from_dict(data)

    def start_streaming_session(
        self,
        media_id: str,
        version_id: str,
        resume_position_secs: int = 0,
    ) -> StreamingSession:
        """Initializes a playback session and returns streaming endpoint URL."""
        payload = {
            "media_id": media_id,
            "version_id": version_id,
            "resume_position_secs": resume_position_secs,
        }
        data = self._request("POST", "/api/v1/streaming/session/start", data=payload)
        return StreamingSession.from_dict(data)

    # -------------------------------------------------------------------------
    # Storage Studio & VFS
    # -------------------------------------------------------------------------

    def storage_roots(self) -> List[StorageRoot]:
        """Lists all enrolled storage roots."""
        data = self._request("GET", "/api/v1/storage/roots")
        return [StorageRoot.from_dict(r) for r in data]

    def browse_directory(self, virtual_path: str = "/") -> DirectoryListing:
        """Browses virtual filesystem directory contents."""
        q = urllib.parse.quote(virtual_path)
        data = self._request("GET", f"/api/v1/files/browse?path={q}")
        return DirectoryListing.from_dict(data)

    # -------------------------------------------------------------------------
    # Zero-Trust Device Pairing
    # -------------------------------------------------------------------------

    def initiate_pairing(self) -> PairingChallenge:
        """Initiates a zero-trust device enrollment challenge."""
        data = self._request("POST", "/api/v1/pairing/initiate")
        return PairingChallenge.from_dict(data)
