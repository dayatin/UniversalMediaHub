"""
Universal Media Hub (UMH) — Official Python Client SDK
"""

from universalmediahub.client import UniversalMediaHubClient
from universalmediahub.exceptions import (
    UMHAuthError,
    UMHError,
    UMHHttpError,
    UMHTimeoutError,
)
from universalmediahub.models import (
    AuthTokens,
    DirectoryListing,
    FileEntry,
    HealthStatus,
    LivenessStatus,
    Movie,
    PairingChallenge,
    PlaybackDecision,
    ReadinessStatus,
    StorageRoot,
    StreamingSession,
    SystemCapabilities,
    SystemInfo,
    UserAccount,
)

__version__ = "0.1.0"
__all__ = [
    "UniversalMediaHubClient",
    "UMHError",
    "UMHHttpError",
    "UMHAuthError",
    "UMHTimeoutError",
    "HealthStatus",
    "LivenessStatus",
    "ReadinessStatus",
    "SystemInfo",
    "SystemCapabilities",
    "AuthTokens",
    "UserAccount",
    "Movie",
    "PlaybackDecision",
    "StreamingSession",
    "StorageRoot",
    "DirectoryListing",
    "FileEntry",
    "PairingChallenge",
]
