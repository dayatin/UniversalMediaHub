"""
Universal Media Hub (UMH) — Python SDK Exceptions
Governed by: UMH-ARCH-BASELINE-V1.0
"""

class UMHError(Exception):
    """Base exception class for all Universal Media Hub SDK errors."""
    pass


class UMHHttpError(UMHError):
    """Raised when the UMH API returns an HTTP 4xx or 5xx status code."""
    def __init__(self, status_code: int, message: str, payload: dict | None = None) -> None:
        super().__init__(f"HTTP {status_code}: {message}")
        self.status_code = status_code
        self.message = message
        self.payload = payload or {}


class UMHAuthError(UMHHttpError):
    """Raised when authentication credentials are invalid or expired."""
    pass


class UMHTimeoutError(UMHError):
    """Raised when a network request times out."""
    pass
