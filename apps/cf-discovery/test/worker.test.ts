import { describe, expect, it } from 'vitest';
import worker, {
	buildMeshCursorSigningMessage,
	buildMeshDeviceSigningMessage,
	buildRegisterSigningMessage,
	buildRevokeSigningMessage,
	MeshSignalingRoom,
	resetDailyQuotaCountersForTest,
	type DiscoveryEndpoints,
	type DiscoveryEnv
} from '../src/index';

class MemoryKVNamespace {
	private store = new Map<string, { value: string; ttl?: number }>();

	async get(key: string, type?: string): Promise<unknown> {
		const entry = this.store.get(key);
		if (!entry) return null;
		if (type === 'json') {
			return JSON.parse(entry.value);
		}
		return entry.value;
	}

	async put(key: string, value: string, opts?: { expirationTtl?: number }): Promise<void> {
		this.store.set(key, { value, ttl: opts?.expirationTtl });
	}

	async delete(key: string): Promise<void> {
		this.store.delete(key);
	}
}

function bytesToHex(bytes: ArrayBuffer | Uint8Array): string {
	const view = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
	return Array.from(view)
		.map((b) => b.toString(16).padStart(2, '0'))
		.join('');
}

async function generateEd25519Identity() {
	const pair = (await crypto.subtle.generateKey('Ed25519', true, ['sign', 'verify'])) as CryptoKeyPair;
	const rawPub = await crypto.subtle.exportKey('raw', pair.publicKey);
	return {
		publicKeyHex: bytesToHex(rawPub),
		privateKey: pair.privateKey
	};
}

async function signMessage(privateKey: CryptoKey, message: string): Promise<string> {
	const sig = await crypto.subtle.sign('Ed25519', privateKey, new TextEncoder().encode(message));
	return bytesToHex(sig);
}

function createTestEnv(kv = new MemoryKVNamespace()): Env {
	return {
		DISCOVERY_KV: kv as unknown as KVNamespace,
		MAX_RECORD_TTL_SECS: '2592000',
		DEFAULT_RECORD_TTL_SECS: '604800',
		REPLAY_WINDOW_MS: '300000'
	};
}

describe('UMH Zero-Knowledge Cloudflare Discovery Worker', () => {
	it('reports zero-knowledge health without media proxying', async () => {
		const env = createTestEnv();
		const res = await worker.fetch(new Request('https://discovery.umh.dev/health'), env);
		expect(res.status).toBe(200);
		const body = (await res.json()) as Record<string, unknown>;
		expect(body.status).toBe('healthy');
		expect(body.zero_knowledge).toBe(true);
		expect(body.media_bytes_proxied).toBe(0);
	});

	it('registers Ed25519-signed endpoints, resolves by code, blocks hijack, and revokes cleanly', async () => {
		const env = createTestEnv();
		const owner = await generateEd25519Identity();
		const attacker = await generateEd25519Identity();
		const code = 'DAYA-7742';
		const fingerprint = 'UMH-DEV-9F2A-44C1-B80E';
		const endpoints: DiscoveryEndpoints = {
			tailscale: 'https://daya.tail393c57.ts.net',
			lan: 'http://192.168.0.111:8080',
			relay: 'umh-relay://relay.example.com:9090'
		};
		const ts = Date.now();
		const registerMsg = buildRegisterSigningMessage({
			code,
			publicKeyHex: owner.publicKeyHex,
			timestampMs: ts,
			endpoints,
			visualFingerprint: fingerprint
		});
		const signatureHex = await signMessage(owner.privateKey, registerMsg);

		// 1. POST /register succeeds
		const regRes = await worker.fetch(
			new Request('https://discovery.umh.dev/register', {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					code,
					public_key_hex: owner.publicKeyHex,
					visual_fingerprint: fingerprint,
					endpoints,
					timestamp_ms: ts,
					signature_hex: signatureHex
				})
			}),
			env
		);
		expect(regRes.status).toBe(200);

		// 2. GET /resolve/:code returns registered zero-knowledge endpoints
		const resolveRes = await worker.fetch(
			new Request('https://discovery.umh.dev/resolve/daya-7742'),
			env
		);
		expect(resolveRes.status).toBe(200);
		expect(resolveRes.headers.get('Cache-Control')).toBe('no-store');
		const resolved = (await resolveRes.json()) as Record<string, unknown>;
		expect(resolved.code).toBe(code);
		expect(resolved.public_key_hex).toBe(owner.publicKeyHex);
		expect(resolved.visual_fingerprint).toBe(fingerprint);
		expect(resolved.endpoints).toEqual(endpoints);

		// 3. Another Hub keypair CANNOT overwrite the existing hub code
		const hijackEndpoints: DiscoveryEndpoints = { public_url: 'https://evil.example.com' };
		const hijackMsg = buildRegisterSigningMessage({
			code,
			publicKeyHex: attacker.publicKeyHex,
			timestampMs: ts,
			endpoints: hijackEndpoints,
			visualFingerprint: null
		});
		const hijackSig = await signMessage(attacker.privateKey, hijackMsg);
		const hijackRes = await worker.fetch(
			new Request('https://discovery.umh.dev/register', {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					code,
					public_key_hex: attacker.publicKeyHex,
					endpoints: hijackEndpoints,
					timestamp_ms: ts,
					signature_hex: hijackSig
				})
			}),
			env
		);
		expect(hijackRes.status).toBe(403);

		// 4. Attacker CANNOT revoke owner's hub code
		const badRevokeSig = await signMessage(
			attacker.privateKey,
			buildRevokeSigningMessage({ code, publicKeyHex: attacker.publicKeyHex, timestampMs: ts })
		);
		const badRevokeRes = await worker.fetch(
			new Request('https://discovery.umh.dev/revoke', {
				method: 'DELETE',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					code,
					public_key_hex: attacker.publicKeyHex,
					timestamp_ms: ts,
					signature_hex: badRevokeSig
				})
			}),
			env
		);
		expect(badRevokeRes.status).toBe(403);

		// 5. Owning Hub revokes cleanly and /resolve returns 404 thereafter
		const revokeSig = await signMessage(
			owner.privateKey,
			buildRevokeSigningMessage({ code, publicKeyHex: owner.publicKeyHex, timestampMs: ts })
		);
		const revokeRes = await worker.fetch(
			new Request('https://discovery.umh.dev/revoke', {
				method: 'DELETE',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					code,
					public_key_hex: owner.publicKeyHex,
					timestamp_ms: ts,
					signature_hex: revokeSig
				})
			}),
			env
		);
		expect(revokeRes.status).toBe(200);

		const afterRevoke = await worker.fetch(
			new Request('https://discovery.umh.dev/resolve/DAYA-7742'),
			env
		);
		expect(afterRevoke.status).toBe(404);
	});

	it('rejects non-JSON media payloads, oversized bodies, tampered signatures, and stale timestamps', async () => {
		const env = createTestEnv();
		const owner = await generateEd25519Identity();

		// Non-JSON / video byte attempt -> 415
		const videoRes = await worker.fetch(
			new Request('https://discovery.umh.dev/register', {
				method: 'POST',
				headers: { 'Content-Type': 'video/mp4' },
				body: new Uint8Array([0, 0, 0, 24])
			}),
			env
		);
		expect(videoRes.status).toBe(415);

		// Oversized payload > 8 KiB -> 413
		const largeRes = await worker.fetch(
			new Request('https://discovery.umh.dev/register', {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ pad: 'A'.repeat(9000) })
			}),
			env
		);
		expect(largeRes.status).toBe(413);

		// Stale timestamp -> 401
		const staleTs = Date.now() - 10 * 60 * 1000;
		const endpoints: DiscoveryEndpoints = { tailscale: 'https://daya.tail393c57.ts.net' };
		const staleSig = await signMessage(
			owner.privateKey,
			buildRegisterSigningMessage({
				code: 'STALE-1111',
				publicKeyHex: owner.publicKeyHex,
				timestampMs: staleTs,
				endpoints,
				visualFingerprint: null
			})
		);
		const staleRes = await worker.fetch(
			new Request('https://discovery.umh.dev/register', {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					code: 'STALE-1111',
					public_key_hex: owner.publicKeyHex,
					endpoints,
					timestamp_ms: staleTs,
					signature_hex: staleSig
				})
			}),
			env
		);
		expect(staleRes.status).toBe(401);

		// Valid timestamp + bad signature -> 401
		const now = Date.now();
		const badSigRes = await worker.fetch(
			new Request('https://discovery.umh.dev/register', {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					code: 'BADSIG-1',
					public_key_hex: owner.publicKeyHex,
					endpoints,
					timestamp_ms: now,
					signature_hex: '00'.repeat(64)
				})
			}),
			env
		);
		expect(badSigRes.status).toBe(401);
	});

	it('enforces daily quota budget with 429 Retry-After and offline fallback hint', async () => {
		resetDailyQuotaCountersForTest();
		const env: DiscoveryEnv = {
			...createTestEnv(),
			DAILY_REQUEST_BUDGET: '2'
		};

		// Two non-health requests consume the daily budget of 2
		const r1 = await worker.fetch(new Request('https://discovery.umh.dev/resolve/MISSING-1'), env);
		expect(r1.status).toBe(404);
		const r2 = await worker.fetch(new Request('https://discovery.umh.dev/resolve/MISSING-2'), env);
		expect(r2.status).toBe(404);

		// Third request hits 429 with Retry-After + offline_fallback
		const r3 = await worker.fetch(new Request('https://discovery.umh.dev/resolve/MISSING-3'), env);
		expect(r3.status).toBe(429);
		expect(Number(r3.headers.get('Retry-After'))).toBeGreaterThanOrEqual(60);
		const body = (await r3.json()) as { error: { code: string; offline_fallback: string } };
		expect(body.error.code).toBe('DAILY_QUOTA_EXCEEDED');
		expect(body.error.offline_fallback).toContain('Direct LAN');

		// /quota introspection remains available
		const qRes = await worker.fetch(new Request('https://discovery.umh.dev/quota'), env);
		expect(qRes.status).toBe(200);
		const qBody = (await qRes.json()) as Record<string, unknown>;
		expect(qBody.requests_used).toBe(2);
		expect(qBody.requests_remaining).toBe(0);
		resetDailyQuotaCountersForTest();
	});

	it('supports D1 Ed25519 device registry, revocation, and lightweight metadata cursors', async () => {
		resetDailyQuotaCountersForTest();
		const devices = new Map<string, Record<string, unknown>>();
		const cursors = new Map<string, Record<string, unknown>>();

		const mockD1 = {
			prepare(sql: string) {
				let bound: unknown[] = [];
				return {
					bind(...args: unknown[]) {
						bound = args;
						return this;
					},
					async run() {
						if (sql.includes('INSERT INTO mesh_devices')) {
							const [id, pk, fp, name, plat, eps, now] = bound;
							devices.set(String(id), {
								device_id: id,
								public_key_hex: pk,
								visual_fingerprint: fp,
								node_name: name,
								platform: plat,
								endpoints_json: eps,
								revoked: 0,
								last_seen_ms: now
							});
						} else if (sql.includes('UPDATE mesh_devices SET revoked = 1')) {
							const [now, id, pk] = bound;
							const rec = devices.get(String(id));
							if (rec && rec.public_key_hex === pk) {
								rec.revoked = 1;
								rec.last_seen_ms = now;
							}
						} else if (sql.includes('INSERT INTO mesh_metadata_cursors')) {
							const [devId, srcId, seq, digest, now] = bound;
							cursors.set(`${devId}:${srcId}`, {
								device_id: devId,
								source_id: srcId,
								last_event_seq: seq,
								root_digest_hex: digest,
								updated_at_ms: now
							});
						}
						return { success: true };
					},
					async first() {
						if (sql.includes('FROM mesh_devices')) {
							return devices.get(String(bound[0])) ?? null;
						}
						return null;
					},
					async all() {
						if (sql.includes('FROM mesh_metadata_cursors')) {
							const devId = String(bound[0]);
							return {
								results: Array.from(cursors.values()).filter((c) => c.device_id === devId)
							};
						}
						return { results: [] };
					}
				};
			}
		};

		const env: DiscoveryEnv = {
			...createTestEnv(),
			MESH_DB: mockD1 as unknown as D1Database
		};
		const id = await generateEd25519Identity();
		const now = Date.now();
		const deviceId = 'dev_laptop_01';

		// 1. Register device in D1
		const regSig = await signMessage(
			id.privateKey,
			buildMeshDeviceSigningMessage({
				action: 'register_device',
				deviceId,
				publicKeyHex: id.publicKeyHex,
				timestampMs: now
			})
		);
		const regRes = await worker.fetch(
			new Request('https://discovery.umh.dev/mesh/devices/register', {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					device_id: deviceId,
					public_key_hex: id.publicKeyHex,
					visual_fingerprint: 'UMH-DEV-1122-3344-5566',
					node_name: 'Laptop Node',
					platform: 'windows',
					endpoints: { tailscale: 'https://daya.tail393c57.ts.net' },
					timestamp_ms: now,
					signature_hex: regSig
				})
			}),
			env
		);
		expect(regRes.status).toBe(200);

		// 2. Push signed metadata cursor
		const curSig = await signMessage(
			id.privateKey,
			buildMeshCursorSigningMessage({
				deviceId,
				publicKeyHex: id.publicKeyHex,
				sourceId: 'root_photos',
				lastEventSeq: 42,
				rootDigestHex: 'ab'.repeat(32),
				timestampMs: now
			})
		);
		const curRes = await worker.fetch(
			new Request('https://discovery.umh.dev/mesh/cursors', {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					device_id: deviceId,
					public_key_hex: id.publicKeyHex,
					source_id: 'root_photos',
					last_event_seq: 42,
					root_digest_hex: 'ab'.repeat(32),
					timestamp_ms: now,
					signature_hex: curSig
				})
			}),
			env
		);
		expect(curRes.status).toBe(200);

		const getCurRes = await worker.fetch(
			new Request(`https://discovery.umh.dev/mesh/cursors/${deviceId}`),
			env
		);
		expect(getCurRes.status).toBe(200);
		const curList = (await getCurRes.json()) as { cursors: Array<{ last_event_seq: number }> };
		expect(curList.cursors).toHaveLength(1);
		expect(curList.cursors[0].last_event_seq).toBe(42);

		// 3. Revoke device in D1
		const revSig = await signMessage(
			id.privateKey,
			buildMeshDeviceSigningMessage({
				action: 'revoke_device',
				deviceId,
				publicKeyHex: id.publicKeyHex,
				timestampMs: now
			})
		);
		const revRes = await worker.fetch(
			new Request(`https://discovery.umh.dev/mesh/devices/${deviceId}/revoke`, {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					device_id: deviceId,
					public_key_hex: id.publicKeyHex,
					timestamp_ms: now,
					signature_hex: revSig
				})
			}),
			env
		);
		expect(revRes.status).toBe(200);

		const lookupRes = await worker.fetch(
			new Request(`https://discovery.umh.dev/mesh/devices/${deviceId}`),
			env
		);
		expect(lookupRes.status).toBe(200);
		const lookupBody = (await lookupRes.json()) as { revoked: boolean };
		expect(lookupBody.revoked).toBe(true);
	});

	it('routes opt-in WebRTC signaling & presence through MeshSignalingRoom DO and rejects binary media', async () => {
		resetDailyQuotaCountersForTest();
		const rooms = new Map<string, MeshSignalingRoom>();
		const mockDoNs = {
			idFromName(name: string) {
				return name as unknown as DurableObjectId;
			},
			get(id: DurableObjectId) {
				const key = String(id);
				let room = rooms.get(key);
				if (!room) {
					room = new MeshSignalingRoom();
					rooms.set(key, room);
				}
				return {
					fetch: (req: Request) => room!.fetch(req)
				};
			}
		};

		const env: DiscoveryEnv = {
			...createTestEnv(),
			SIGNALING_ROOM: mockDoNs as unknown as DurableObjectNamespace
		};

		// Binary video payload must be rejected with 415
		const binRes = await worker.fetch(
			new Request('https://discovery.umh.dev/mesh/signal/room_home', {
				method: 'POST',
				headers: { 'Content-Type': 'video/mp4' },
				body: new Uint8Array([0, 0, 0, 24])
			}),
			env
		);
		expect(binRes.status).toBe(415);

		// Post SDP offer signal for peer_b
		const offerRes = await worker.fetch(
			new Request('https://discovery.umh.dev/mesh/signal/room_home', {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					from_device_id: 'peer_a',
					to_device_id: 'peer_b',
					sdp: 'v=0'
				})
			}),
			env
		);
		expect(offerRes.status).toBe(202);

		// Peer B polls its queued signal
		const pollRes = await worker.fetch(
			new Request('https://discovery.umh.dev/mesh/signal/room_home?for_device=peer_b'),
			env
		);
		expect(pollRes.status).toBe(200);
		const pollBody = (await pollRes.json()) as { signals: Array<{ from_device_id: string }> };
		expect(pollBody.signals).toHaveLength(1);
		expect(pollBody.signals[0].from_device_id).toBe('peer_a');

		// Presence heartbeat & query
		const presRes = await worker.fetch(
			new Request('https://discovery.umh.dev/mesh/presence/room_home', {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					device_id: 'peer_a',
					node_name: 'Living Room PC',
					active_tier: 'direct_lan'
				})
			}),
			env
		);
		expect(presRes.status).toBe(200);
		const presBody = (await presRes.json()) as { peers: Array<{ device_id: string }> };
		expect(presBody.peers).toHaveLength(1);
		expect(presBody.peers[0].device_id).toBe('peer_a');
	});
});
