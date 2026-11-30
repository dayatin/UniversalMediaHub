"""
Unit tests for the Universal Media Hub Python SDK.
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..")))

from universalmediahub import (
    UniversalMediaHubClient,
    HealthStatus,
    LivenessStatus,
    ReadinessStatus,
    SystemInfo,
    AuthTokens,
    UserAccount,
    FileEntry,
    DirectoryListing,
)

class TestModels(unittest.TestCase):
    def test_health_status_from_dict(self):
        data = {
            "status": "healthy",
            "node_id": "test_node_123",
            "visual_fingerprint": "UMH-DEV-1234",
            "node_role": "PrimaryHub",
            "version": "0.1.0",
            "uptime_secs": 1200,
            "database": "connected",
        }
        health = HealthStatus.from_dict(data)
        self.assertEqual(health.status, "healthy")
        self.assertEqual(health.node_id, "test_node_123")
        self.assertEqual(health.uptime_secs, 1200)

    def test_liveness_and_readiness_from_dict(self):
        liveness_data = {
            "status": "alive",
            "node_id": "node_1",
            "uptime_secs": 50,
            "timestamp_ms": 1770000000000,
        }
        liveness = LivenessStatus.from_dict(liveness_data)
        self.assertEqual(liveness.status, "alive")

        readiness_data = {
            "status": "ready",
            "ready": True,
            "node_id": "node_1",
            "role": "PrimaryHub",
            "checks": {"db": "ok"},
            "failure_reasons": [],
        }
        readiness = ReadinessStatus.from_dict(readiness_data)
        self.assertTrue(readiness.ready)

    def test_directory_listing_from_dict(self):
        data = {
            "path": "/movies",
            "entries": [
                {
                    "name": "inception.mkv",
                    "path": "/movies/inception.mkv",
                    "is_directory": False,
                    "size_bytes": 1024000,
                    "modified_at": 1770000000,
                    "blake3_hash": "abcdef123456",
                }
            ],
        }
        listing = DirectoryListing.from_dict(data)
        self.assertEqual(listing.path, "/movies")
        self.assertEqual(len(listing.entries), 1)
        self.assertEqual(listing.entries[0].name, "inception.mkv")
        self.assertFalse(listing.entries[0].is_directory)

class TestClientInitialization(unittest.TestCase):
    def test_client_init_and_tokens(self):
        client = UniversalMediaHubClient("http://localhost:8080/")
        self.assertEqual(client.base_url, "http://localhost:8080")
        self.assertIsNone(client.token)

        client.set_token("token_abc")
        self.assertEqual(client.token, "token_abc")


if __name__ == "__main__":
    unittest.main()
