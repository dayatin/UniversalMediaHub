/**
 * Browser MediaCapabilities, WebCodecs (VideoDecoder) & MSE CMAF/fMP4 Probe (Subphase 4.2.1).
 *
 * Replaces static Safari-only HEVC gating with real browser decode capability probing
 * so Chrome/Edge/Firefox/Safari clients can DirectStream HEVC & AV1 over CMAF fMP4
 * without triggering unnecessary Stage-4 transcodes.
 */

import type { ClientDeviceProfile } from '$lib/types/streaming';

export interface BrowserMediaProbeResult {
	supportsH264: boolean;
	supportsHevc: boolean;
	supportsAv1: boolean;
	supportsVp9: boolean;
	isHdrCapable: boolean;
	probedViaMediaCapabilities: boolean;
	probedViaWebCodecs: boolean;
	probedAtMs: number;
}

const CODEC_STRINGS = {
	h264: ['avc1.640028', 'avc1.4D401F'],
	hevc: ['hvc1.1.6.L120.B0', 'hev1.1.6.L93.B0', 'hvc1.2.4.L150.B0'],
	av1: ['av01.0.08M.08', 'av01.0.04M.08'],
	vp9: ['vp09.00.41.08', 'vp09.00.10.08']
} as const;

let cachedProbe: BrowserMediaProbeResult | null = null;
let inflightProbe: Promise<BrowserMediaProbeResult> | null = null;

function canPlayOrMse(videoEl: HTMLVideoElement | null, mimeCodec: string): boolean {
	if (videoEl && typeof videoEl.canPlayType === 'function') {
		if (videoEl.canPlayType(mimeCodec)) return true;
	}
	if (
		typeof window !== 'undefined' &&
		'MediaSource' in window &&
		typeof (window as unknown as { MediaSource?: { isTypeSupported?: (t: string) => boolean } })
			.MediaSource?.isTypeSupported === 'function'
	) {
		return Boolean(
			(
				window as unknown as { MediaSource: { isTypeSupported: (t: string) => boolean } }
			).MediaSource.isTypeSupported(mimeCodec)
		);
	}
	return false;
}

export function detectSyncVideoCapabilities(): BrowserMediaProbeResult {
	let supportsH264 = true;
	let supportsHevc = false;
	let supportsAv1 = false;
	let supportsVp9 = false;
	let isHdrCapable = false;

	if (typeof window !== 'undefined' && typeof document !== 'undefined') {
		const videoEl =
			typeof document.createElement === 'function' ? document.createElement('video') : null;

		supportsH264 = CODEC_STRINGS.h264.some((c) =>
			canPlayOrMse(videoEl, `video/mp4; codecs="${c}"`)
		);
		supportsHevc = CODEC_STRINGS.hevc.some((c) =>
			canPlayOrMse(videoEl, `video/mp4; codecs="${c}"`)
		);
		supportsAv1 = CODEC_STRINGS.av1.some((c) =>
			canPlayOrMse(videoEl, `video/mp4; codecs="${c}"`)
		);
		supportsVp9 = CODEC_STRINGS.vp9.some(
			(c) =>
				canPlayOrMse(videoEl, `video/mp4; codecs="${c}"`) ||
				canPlayOrMse(videoEl, `video/webm; codecs="${c}"`)
		);

		if (typeof window.matchMedia === 'function') {
			isHdrCapable = Boolean(window.matchMedia('(dynamic-range: high)').matches);
		}
	}

	return {
		supportsH264,
		supportsHevc,
		supportsAv1,
		supportsVp9,
		isHdrCapable,
		probedViaMediaCapabilities: false,
		probedViaWebCodecs: false,
		probedAtMs: Date.now()
	};
}

async function queryMediaCapabilities(contentType: string, hdr = false): Promise<boolean> {
	if (
		typeof navigator === 'undefined' ||
		!('mediaCapabilities' in navigator) ||
		typeof navigator.mediaCapabilities?.decodingInfo !== 'function'
	) {
		return false;
	}
	try {
		const info = await navigator.mediaCapabilities.decodingInfo({
			type: 'media-source',
			video: {
				contentType,
				width: 3840,
				height: 2160,
				bitrate: 20_000_000,
				framerate: 30,
				...(hdr ? { transferFunction: 'pq' as TransferFunction } : {})
			}
		});
		return Boolean(info?.supported);
	} catch {
		return false;
	}
}

async function queryWebCodecsDecoder(codec: string): Promise<boolean> {
	const vd = (
		globalThis as unknown as {
			VideoDecoder?: { isConfigSupported?: (cfg: { codec: string }) => Promise<{ supported?: boolean }> };
		}
	).VideoDecoder;
	if (!vd || typeof vd.isConfigSupported !== 'function') {
		return false;
	}
	try {
		const res = await vd.isConfigSupported({ codec });
		return Boolean(res?.supported);
	} catch {
		return false;
	}
}

async function checkCodecAsync(
	codecs: readonly string[],
	containerMime: string
): Promise<{ supported: boolean; usedMediaCaps: boolean; usedWebCodecs: boolean }> {
	let usedMediaCaps = false;
	let usedWebCodecs = false;

	const hasMc =
		typeof navigator !== 'undefined' &&
		'mediaCapabilities' in navigator &&
		typeof navigator.mediaCapabilities?.decodingInfo === 'function';
	const hasWc =
		typeof (globalThis as unknown as { VideoDecoder?: { isConfigSupported?: unknown } }).VideoDecoder
			?.isConfigSupported === 'function';

	for (const codec of codecs) {
		if (hasMc) {
			usedMediaCaps = true;
			if (await queryMediaCapabilities(`${containerMime}; codecs="${codec}"`)) {
				return { supported: true, usedMediaCaps: true, usedWebCodecs };
			}
		}
		if (hasWc) {
			usedWebCodecs = true;
			if (await queryWebCodecsDecoder(codec)) {
				return { supported: true, usedMediaCaps, usedWebCodecs: true };
			}
		}
	}

	return { supported: false, usedMediaCaps, usedWebCodecs };
}

/**
 * Probes browser decoding support asynchronously via MediaCapabilities (`media-source`)
 * and WebCodecs (`VideoDecoder.isConfigSupported`) and caches the result for playback negotiation.
 */
export async function probeBrowserMediaCapabilities(forceRefresh = false): Promise<BrowserMediaProbeResult> {
	if (cachedProbe && !forceRefresh) {
		return cachedProbe;
	}
	if (inflightProbe && !forceRefresh) {
		return inflightProbe;
	}

	inflightProbe = (async () => {
		const sync = detectSyncVideoCapabilities();
		const [h264Res, hevcRes, av1Res, vp9Res, hdrMc] = await Promise.all([
			checkCodecAsync(CODEC_STRINGS.h264, 'video/mp4'),
			checkCodecAsync(CODEC_STRINGS.hevc, 'video/mp4'),
			checkCodecAsync(CODEC_STRINGS.av1, 'video/mp4'),
			checkCodecAsync(CODEC_STRINGS.vp9, 'video/webm'),
			queryMediaCapabilities('video/mp4; codecs="hvc1.2.4.L150.B0"', true)
		]);

		const merged: BrowserMediaProbeResult = {
			supportsH264: sync.supportsH264 || h264Res.supported,
			supportsHevc: sync.supportsHevc || hevcRes.supported,
			supportsAv1: sync.supportsAv1 || av1Res.supported,
			supportsVp9: sync.supportsVp9 || vp9Res.supported,
			isHdrCapable: sync.isHdrCapable || hdrMc,
			probedViaMediaCapabilities:
				h264Res.usedMediaCaps || hevcRes.usedMediaCaps || av1Res.usedMediaCaps || vp9Res.usedMediaCaps,
			probedViaWebCodecs:
				h264Res.usedWebCodecs || hevcRes.usedWebCodecs || av1Res.usedWebCodecs || vp9Res.usedWebCodecs,
			probedAtMs: Date.now()
		};
		cachedProbe = merged;
		inflightProbe = null;
		return merged;
	})();

	return inflightProbe;
}

export async function warmBrowserMediaProbe(): Promise<BrowserMediaProbeResult> {
	return probeBrowserMediaCapabilities(false);
}

export function getCachedBrowserMediaProbe(): BrowserMediaProbeResult | null {
	return cachedProbe;
}

export function resetBrowserMediaProbeCacheForTest(): void {
	cachedProbe = null;
	inflightProbe = null;
}

/**
 * Builds `ClientDeviceProfile` synchronously from cached WebCodecs/MediaCapabilities
 * results + synchronous `canPlayType`/`MediaSource.isTypeSupported` checks.
 */
export function buildClientDeviceProfile(): ClientDeviceProfile {
	const base = cachedProbe ?? detectSyncVideoCapabilities();
	return {
		supports_hevc: base.supportsHevc,
		supports_av1: base.supportsAv1,
		supports_vp9: base.supportsVp9,
		supports_h264: base.supportsH264,
		max_resolution: 'Uhd4k',
		audio_codecs: ['Aac', 'Opus', 'Mp3', 'Flac'],
		display_width: typeof window !== 'undefined' ? window.innerWidth : 1920,
		display_height: typeof window !== 'undefined' ? window.innerHeight : 1080,
		is_hdr_capable: base.isHdrCapable
	};
}
