# @universalmediahub/sdk

Official TypeScript & JavaScript Client SDK for Universal Media Hub (UMH).

## Installation

```bash
npm install @universalmediahub/sdk
```

## Quick Start

```typescript
import { UniversalMediaHubClient, UniversalMediaHubWs } from "@universalmediahub/sdk";

// 1. Initialize client
const client = new UniversalMediaHubClient({
  baseUrl: "http://127.0.0.1:8080",
});

// 2. Authenticate
const tokens = await client.auth.login({
  username: "admin",
  password: "MySuperPassword123!",
});

// 3. Query Media Catalog
const movies = await client.media.movies({ page: 1, pageSize: 20 });
console.log(`Loaded ${movies.total_count} movies`);

// 4. Start Streaming Session
const session = await client.streaming.startSession({
  media_id: movies.items[0].id,
  version_id: movies.items[0].versions[0].id,
});
console.log(`Stream URL: ${session.stream_url}`);

// 5. Real-Time WebSocket Telemetry
const ws = new UniversalMediaHubWs("http://127.0.0.1:8080", tokens.access_token);
ws.connect();
ws.subscribe("telemetry", (data) => {
  console.log("Host telemetry:", data);
});
```
