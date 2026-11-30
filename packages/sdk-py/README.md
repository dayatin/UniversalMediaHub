# universalmediahub (Python SDK)

Official Python Client SDK for Universal Media Hub (UMH).

- **Zero External Dependencies:** Built with modern Python 3.10+ standard libraries (`urllib`, `dataclasses`, `json`).
- **Full API Coverage:** Health probes, Prometheus metrics, JWT authentication, Storage Studio, Media Catalog, and Streaming sessions.

## Installation

```bash
pip install universalmediahub
```

## Quick Start

```python
from universalmediahub import UniversalMediaHubClient

# 1. Initialize client
client = UniversalMediaHubClient("http://127.0.0.1:8080")

# 2. Check health and liveness
health = client.health()
print(f"Node: {health.node_id} | Status: {health.status} | Role: {health.node_role}")

# 3. Authenticate
tokens = client.login("admin", "MySuperPassword123!")
print(f"Logged in, token expires in {tokens.expires_in_secs}s")

# 4. Query Media Catalog
movies = client.movies(page=1, page_size=10)
print(f"Found {movies.get('total_count')} movies")

# 5. Evaluate Playback Decision
decision = client.evaluate_playback_decision(
    media_id="movie_123",
    version_id="ver_456",
    client_profile={"platform": "DesktopMpv"}
)
print(f"Playback decision: {decision.decision_type} (can play: {decision.can_play})")
```
