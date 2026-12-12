import { describe, expect, it } from 'vitest';
import worker, {
	buildRegisterSigningMessage,
	buildRevokeSigningMessage,
	type DiscoveryEndpoints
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
});
