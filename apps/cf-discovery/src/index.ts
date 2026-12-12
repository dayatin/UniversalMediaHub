/**
 * Universal Media Hub (UMH) — Zero-Knowledge Discovery Worker
 *
 * Deployed on Cloudflare Workers + KV Free Tier (100k req/day).
 * Stores ONLY signed Ed25519 Hub public keys, visual fingerprints (`UMH-DEV-...`),
 * and discovery endpoint URLs (Tailscale HTTPS / LAN / E2EE Relay).
 * Zero media bytes, credentials, or user filenames ever traverse this Worker.
 */

const MAX_BODY_BYTES = 8192;
const DEFAULT_TTL_SECS = 604800; // 7 days
const MIN_TTL_SECS = 60;
const MAX_TTL_SECS = 2592000; // 30 days
const DEFAULT_REPLAY_WINDOW_MS = 300000; // 5 minutes
const CODE_PATTERN = /^[A-Z0-9-]{4,32}$/;
const HEX_64_PATTERN = /^[0-9a-f]{64}$/;
const HEX_128_PATTERN = /^[0-9a-f]{128}$/;
const FINGERPRINT_PATTERN = /^UMH-DEV-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4}$/;

export interface DiscoveryEndpoints {
	tailscale?: string;
	lan?: string;
	relay?: string;
	public_url?: string;
}

export interface RegisterRequestBody {
	code: string;
	public_key_hex: string;
	visual_fingerprint?: string;
	endpoints: DiscoveryEndpoints;
	timestamp_ms: number;
	ttl_secs?: number;
	signature_hex: string;
}

export interface RevokeRequestBody {
	code: string;
	public_key_hex: string;
	timestamp_ms: number;
	signature_hex: string;
}

export interface StoredDiscoveryRecord {
	code: string;
	public_key_hex: string;
	visual_fingerprint: string | null;
	endpoints: DiscoveryEndpoints;
	updated_at_ms: number;
	expires_at_ms: number;
}

function jsonResponse(body: unknown, status = 200, corsHeaders: Record<string, string> = {}): Response {
	return new Response(JSON.stringify(body), {
		status,
		headers: {
			'Content-Type': 'application/json; charset=utf-8',
			'Cache-Control': 'no-store',
			'X-Content-Type-Options': 'nosniff',
			...corsHeaders
		}
	});
}

function errorResponse(
	status: number,
	code: string,
	message: string,
	corsHeaders: Record<string, string> = {}
): Response {
	return jsonResponse({ error: { code, message } }, status, corsHeaders);
}

function buildCorsHeaders(request: Request, env: Env): Record<string, string> {
	const origin = request.headers.get('Origin')?.trim() || '';
	const allowRaw = (env as unknown as { ALLOWED_WEB_ORIGINS?: string }).ALLOWED_WEB_ORIGINS || '';
	const allowedList = allowRaw
		.split(',')
		.map((s) => s.trim().replace(/\/+$/, '').toLowerCase())
		.filter(Boolean);

	const headers: Record<string, string> = {
		'Access-Control-Allow-Methods': 'GET, POST, DELETE, OPTIONS',
		'Access-Control-Allow-Headers': 'Content-Type, Accept',
		Vary: 'Origin'
	};

	if (origin) {
		const cleanOrigin = origin.replace(/\/+$/, '').toLowerCase();
		if (allowedList.length === 0 || allowedList.includes(cleanOrigin)) {
			headers['Access-Control-Allow-Origin'] = origin;
		}
	}

	return headers;
}

export function normalizeHubCode(raw: string): string | null {
	const clean = raw.trim().toUpperCase().replace(/[^A-Z0-9-]/g, '');
	if (!CODE_PATTERN.test(clean)) return null;
	return clean;
}

function sanitizeEndpointUrl(raw: unknown, allowRelayScheme = false): string | undefined {
	if (typeof raw !== 'string') return undefined;
	const trimmed = raw.trim().replace(/\/+$/, '');
	if (!trimmed || trimmed.length > 512 || /\s/.test(trimmed)) return undefined;
	try {
		const parsed = new URL(trimmed);
		const validProtocol =
			parsed.protocol === 'https:' ||
			parsed.protocol === 'http:' ||
			(allowRelayScheme && parsed.protocol === 'umh-relay:');
		if (!validProtocol || parsed.username || parsed.password || !parsed.hostname) {
			return undefined;
		}
		if (parsed.protocol === 'umh-relay:') {
			return `umh-relay://${parsed.host}`;
		}
		return parsed.origin;
	} catch {
		return undefined;
	}
}

function sanitizeEndpoints(raw: unknown): DiscoveryEndpoints | null {
	if (!raw || typeof raw !== 'object') return null;
	const input = raw as Record<string, unknown>;
	const endpoints: DiscoveryEndpoints = {};
	const tailscale = sanitizeEndpointUrl(input.tailscale, false);
	const lan = sanitizeEndpointUrl(input.lan, false);
	const relay = sanitizeEndpointUrl(input.relay, true);
	const publicUrl = sanitizeEndpointUrl(input.public_url, false);

	if (tailscale) endpoints.tailscale = tailscale;
	if (lan) endpoints.lan = lan;
	if (relay) endpoints.relay = relay;
	if (publicUrl) endpoints.public_url = publicUrl;

	if (!endpoints.tailscale && !endpoints.lan && !endpoints.relay && !endpoints.public_url) {
		return null;
	}
	return endpoints;
}

function hexToBytes(hex: string): Uint8Array {
	const bytes = new Uint8Array(hex.length / 2);
	for (let i = 0; i < bytes.length; i++) {
		bytes[i] = Number.parseInt(hex.slice(i * 2, i * 2 + 2), 16);
	}
	return bytes;
}

function toArrayBuffer(bytes: Uint8Array): ArrayBuffer {
	const buf = new ArrayBuffer(bytes.byteLength);
	new Uint8Array(buf).set(bytes);
	return buf;
}

async function timingSafeStringEqual(a: string, b: string): Promise<boolean> {
	const encoder = new TextEncoder();
	const [hashA, hashB] = await Promise.all([
		crypto.subtle.digest('SHA-256', encoder.encode(a)),
		crypto.subtle.digest('SHA-256', encoder.encode(b))
	]);
	const subtle = crypto.subtle as unknown as {
		timingSafeEqual?: (x: ArrayBuffer, y: ArrayBuffer) => boolean;
	};
	if (typeof subtle.timingSafeEqual === 'function') {
		return subtle.timingSafeEqual(hashA, hashB);
	}
	const viewA = new Uint8Array(hashA);
	const viewB = new Uint8Array(hashB);
	let diff = 0;
	for (let i = 0; i < viewA.length; i++) {
		diff |= viewA[i] ^ viewB[i];
	}
	return diff === 0;
}

export function buildRegisterSigningMessage(params: {
	code: string;
	publicKeyHex: string;
	timestampMs: number;
	endpoints: DiscoveryEndpoints;
	visualFingerprint: string | null;
}): string {
	return [
		'umh-discovery-v1',
		'register',
		params.code,
		params.publicKeyHex,
		String(params.timestampMs),
		params.endpoints.tailscale ?? '',
		params.endpoints.lan ?? '',
		params.endpoints.relay ?? '',
		params.endpoints.public_url ?? '',
		params.visualFingerprint ?? ''
	].join('\n');
}

export function buildRevokeSigningMessage(params: {
	code: string;
	publicKeyHex: string;
	timestampMs: number;
}): string {
	return ['umh-discovery-v1', 'revoke', params.code, params.publicKeyHex, String(params.timestampMs)].join(
		'\n'
	);
}

async function verifyEd25519Signature(
	publicKeyHex: string,
	signatureHex: string,
	message: string
): Promise<boolean> {
	if (!HEX_64_PATTERN.test(publicKeyHex) || !HEX_128_PATTERN.test(signatureHex)) {
		return false;
	}
	try {
		const pubBytes = toArrayBuffer(hexToBytes(publicKeyHex));
		const sigBytes = toArrayBuffer(hexToBytes(signatureHex));
		const msgBytes = toArrayBuffer(new TextEncoder().encode(message));
		const key = await crypto.subtle.importKey('raw', pubBytes, { name: 'Ed25519' }, false, ['verify']);
		return await crypto.subtle.verify('Ed25519', key, sigBytes, msgBytes);
	} catch {
		return false;
	}
}

async function readBoundedJson<T>(request: Request): Promise<{ ok: true; data: T } | { ok: false; status: number; code: string; message: string }> {
	const contentType = request.headers.get('Content-Type') || '';
	if (!contentType.toLowerCase().includes('application/json')) {
		return {
			ok: false,
			status: 415,
			code: 'UNSUPPORTED_MEDIA_TYPE',
			message: 'Only application/json payloads are accepted (zero media bytes permitted).'
		};
	}

	const contentLengthHeader = request.headers.get('Content-Length');
	if (contentLengthHeader) {
		const declaredLen = Number(contentLengthHeader);
		if (Number.isFinite(declaredLen) && declaredLen > MAX_BODY_BYTES) {
			return {
				ok: false,
				status: 413,
				code: 'PAYLOAD_TOO_LARGE',
				message: `Payload exceeds maximum ${MAX_BODY_BYTES} bytes discovery control limit.`
			};
		}
	}

	const rawBuf = await request.arrayBuffer();
	if (rawBuf.byteLength > MAX_BODY_BYTES) {
		return {
			ok: false,
			status: 413,
			code: 'PAYLOAD_TOO_LARGE',
			message: `Payload exceeds maximum ${MAX_BODY_BYTES} bytes discovery control limit.`
		};
	}

	try {
		const text = new TextDecoder().decode(rawBuf);
		const parsed = JSON.parse(text) as T;
		return { ok: true, data: parsed };
	} catch {
		return {
			ok: false,
			status: 400,
			code: 'INVALID_JSON',
			message: 'Malformed JSON body.'
		};
	}
}

function checkTimestampWindow(timestampMs: unknown, env: Env): boolean {
	if (typeof timestampMs !== 'number' || !Number.isFinite(timestampMs)) {
		return false;
	}
	const configuredWindow = Number((env as unknown as { REPLAY_WINDOW_MS?: string }).REPLAY_WINDOW_MS);
	const windowMs = Number.isFinite(configuredWindow) && configuredWindow > 0 ? configuredWindow : DEFAULT_REPLAY_WINDOW_MS;
	return Math.abs(Date.now() - timestampMs) <= windowMs;
}

export default {
	async fetch(request: Request, env: Env): Promise<Response> {
		const corsHeaders = buildCorsHeaders(request, env);
		const url = new URL(request.url);
		const path = url.pathname.replace(/\/+$/, '') || '/';

		if (request.method === 'OPTIONS') {
			return new Response(null, { status: 204, headers: corsHeaders });
		}

		try {
			if (request.method === 'GET' && path === '/health') {
				return jsonResponse(
					{
						status: 'healthy',
						service: 'umh-cf-discovery',
						zero_knowledge: true,
						media_bytes_proxied: 0
					},
					200,
					corsHeaders
				);
			}

			if (request.method === 'POST' && path === '/register') {
				const parsed = await readBoundedJson<RegisterRequestBody>(request);
				if (!parsed.ok) {
					return errorResponse(parsed.status, parsed.code, parsed.message, corsHeaders);
				}
				const body = parsed.data;
				const normalizedCode = typeof body.code === 'string' ? normalizeHubCode(body.code) : null;
				if (!normalizedCode) {
					return errorResponse(400, 'INVALID_CODE', 'Hub code must be 4-32 uppercase alphanumeric/hyphen characters.', corsHeaders);
				}
				const publicKeyHex = typeof body.public_key_hex === 'string' ? body.public_key_hex.trim().toLowerCase() : '';
				const signatureHex = typeof body.signature_hex === 'string' ? body.signature_hex.trim().toLowerCase() : '';
				if (!HEX_64_PATTERN.test(publicKeyHex) || !HEX_128_PATTERN.test(signatureHex)) {
					return errorResponse(400, 'INVALID_KEY_OR_SIGNATURE', 'Expected 32-byte Ed25519 public_key_hex and 64-byte signature_hex.', corsHeaders);
				}
				if (!checkTimestampWindow(body.timestamp_ms, env)) {
					return errorResponse(401, 'STALE_TIMESTAMP', 'Signature timestamp outside allowed replay window.', corsHeaders);
				}

				const endpoints = sanitizeEndpoints(body.endpoints);
				if (!endpoints) {
					return errorResponse(400, 'INVALID_ENDPOINTS', 'At least one valid https://, http://, or umh-relay:// endpoint is required.', corsHeaders);
				}

				const visualFingerprint =
					typeof body.visual_fingerprint === 'string' && body.visual_fingerprint.trim()
						? body.visual_fingerprint.trim().toUpperCase()
						: null;
				if (visualFingerprint && !FINGERPRINT_PATTERN.test(visualFingerprint)) {
					return errorResponse(400, 'INVALID_FINGERPRINT', 'visual_fingerprint must match UMH-DEV-XXXX-XXXX-XXXX.', corsHeaders);
				}

				const msg = buildRegisterSigningMessage({
					code: normalizedCode,
					publicKeyHex,
					timestampMs: body.timestamp_ms,
					endpoints,
					visualFingerprint
				});
				const sigValid = await verifyEd25519Signature(publicKeyHex, signatureHex, msg);
				if (!sigValid) {
					return errorResponse(401, 'INVALID_SIGNATURE', 'Ed25519 signature verification failed.', corsHeaders);
				}

				const kvKey = `hub:${normalizedCode}`;
				const existing = (await env.DISCOVERY_KV.get(kvKey, 'json')) as StoredDiscoveryRecord | null;
				if (existing) {
					const sameOwner = await timingSafeStringEqual(existing.public_key_hex, publicKeyHex);
					if (!sameOwner) {
						return errorResponse(403, 'HUB_CODE_OWNERSHIP_CONFLICT', 'Hub code is already registered to a different Ed25519 identity.', corsHeaders);
					}
				}

				const configuredDefaultTtl = Number((env as unknown as { DEFAULT_RECORD_TTL_SECS?: string }).DEFAULT_RECORD_TTL_SECS);
				const defaultTtl = Number.isFinite(configuredDefaultTtl) ? configuredDefaultTtl : DEFAULT_TTL_SECS;
				const requestedTtl = typeof body.ttl_secs === 'number' && Number.isFinite(body.ttl_secs) ? Math.trunc(body.ttl_secs) : defaultTtl;
				const expirationTtl = Math.min(Math.max(requestedTtl, MIN_TTL_SECS), MAX_TTL_SECS);
				const nowMs = Date.now();

				const record: StoredDiscoveryRecord = {
					code: normalizedCode,
					public_key_hex: publicKeyHex,
					visual_fingerprint: visualFingerprint,
					endpoints,
					updated_at_ms: nowMs,
					expires_at_ms: nowMs + expirationTtl * 1000
				};

				await env.DISCOVERY_KV.put(kvKey, JSON.stringify(record), { expirationTtl });
				console.log(JSON.stringify({ event: 'hub_registered', code: normalizedCode, ttl_secs: expirationTtl }));
				return jsonResponse(record, 200, corsHeaders);
			}

			if (request.method === 'GET' && path.startsWith('/resolve/')) {
				const rawCode = decodeURIComponent(path.slice('/resolve/'.length));
				const normalizedCode = normalizeHubCode(rawCode);
				if (!normalizedCode) {
					return errorResponse(400, 'INVALID_CODE', 'Malformed hub discovery code.', corsHeaders);
				}
				const record = (await env.DISCOVERY_KV.get(`hub:${normalizedCode}`, 'json')) as StoredDiscoveryRecord | null;
				if (!record) {
					return errorResponse(404, 'NOT_FOUND', `No active hub registered for code ${normalizedCode}.`, corsHeaders);
				}
				return jsonResponse(record, 200, corsHeaders);
			}

			if (request.method === 'DELETE' && (path === '/revoke' || path.startsWith('/revoke/'))) {
				const parsed = await readBoundedJson<RevokeRequestBody>(request);
				if (!parsed.ok) {
					return errorResponse(parsed.status, parsed.code, parsed.message, corsHeaders);
				}
				const body = parsed.data;
				const pathCode = path.startsWith('/revoke/') ? decodeURIComponent(path.slice('/revoke/'.length)) : '';
				const normalizedCode = normalizeHubCode(typeof body.code === 'string' && body.code.trim() ? body.code : pathCode);
				if (!normalizedCode) {
					return errorResponse(400, 'INVALID_CODE', 'Hub code is required for revocation.', corsHeaders);
				}
				const publicKeyHex = typeof body.public_key_hex === 'string' ? body.public_key_hex.trim().toLowerCase() : '';
				const signatureHex = typeof body.signature_hex === 'string' ? body.signature_hex.trim().toLowerCase() : '';
				if (!HEX_64_PATTERN.test(publicKeyHex) || !HEX_128_PATTERN.test(signatureHex)) {
					return errorResponse(400, 'INVALID_KEY_OR_SIGNATURE', 'Expected 32-byte Ed25519 public_key_hex and 64-byte signature_hex.', corsHeaders);
				}
				if (!checkTimestampWindow(body.timestamp_ms, env)) {
					return errorResponse(401, 'STALE_TIMESTAMP', 'Revoke signature timestamp outside allowed replay window.', corsHeaders);
				}

				const msg = buildRevokeSigningMessage({
					code: normalizedCode,
					publicKeyHex,
					timestampMs: body.timestamp_ms
				});
				const sigValid = await verifyEd25519Signature(publicKeyHex, signatureHex, msg);
				if (!sigValid) {
					return errorResponse(401, 'INVALID_SIGNATURE', 'Ed25519 revoke signature verification failed.', corsHeaders);
				}

				const kvKey = `hub:${normalizedCode}`;
				const existing = (await env.DISCOVERY_KV.get(kvKey, 'json')) as StoredDiscoveryRecord | null;
				if (!existing) {
					return errorResponse(404, 'NOT_FOUND', `No active hub registered for code ${normalizedCode}.`, corsHeaders);
				}
				const sameOwner = await timingSafeStringEqual(existing.public_key_hex, publicKeyHex);
				if (!sameOwner) {
					return errorResponse(403, 'HUB_CODE_OWNERSHIP_CONFLICT', 'Only the owning Ed25519 identity may revoke this hub code.', corsHeaders);
				}

				await env.DISCOVERY_KV.delete(kvKey);
				console.log(JSON.stringify({ event: 'hub_revoked', code: normalizedCode }));
				return jsonResponse({ revoked: true, code: normalizedCode }, 200, corsHeaders);
			}

			return errorResponse(404, 'NOT_FOUND', 'Discovery route not found.', corsHeaders);
		} catch (err) {
			const message = err instanceof Error ? err.message : 'Unknown error';
			console.error(JSON.stringify({ event: 'worker_error', path, error: message }));
			return errorResponse(500, 'INTERNAL_ERROR', 'Internal discovery error.', corsHeaders);
		}
	}
} satisfies ExportedHandler<Env>;
