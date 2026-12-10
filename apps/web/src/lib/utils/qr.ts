/**
 * Minimal self-contained ISO/IEC 18004 QR Code matrix generator (Byte mode, ECC Level L, Versions 1..9).
 * Generates real scannable QR SVG paths without external dependencies.
 */

interface QrVersionSpec {
	version: number;
	size: number;
	dataCodewords: number;
	ecPerBlock: number;
	blocks: number;
	align: number[];
}

const VERSION_SPECS: QrVersionSpec[] = [
	{ version: 1, size: 21, dataCodewords: 19, ecPerBlock: 7, blocks: 1, align: [] },
	{ version: 2, size: 25, dataCodewords: 34, ecPerBlock: 10, blocks: 1, align: [6, 18] },
	{ version: 3, size: 29, dataCodewords: 55, ecPerBlock: 15, blocks: 1, align: [6, 22] },
	{ version: 4, size: 33, dataCodewords: 80, ecPerBlock: 20, blocks: 1, align: [6, 26] },
	{ version: 5, size: 37, dataCodewords: 108, ecPerBlock: 26, blocks: 1, align: [6, 30] },
	{ version: 6, size: 41, dataCodewords: 136, ecPerBlock: 18, blocks: 2, align: [6, 34] },
	{ version: 7, size: 45, dataCodewords: 156, ecPerBlock: 20, blocks: 2, align: [6, 22, 38] },
	{ version: 8, size: 49, dataCodewords: 194, ecPerBlock: 24, blocks: 2, align: [6, 24, 42] },
	{ version: 9, size: 53, dataCodewords: 232, ecPerBlock: 30, blocks: 2, align: [6, 26, 46] }
];

// GF(256) with primitive polynomial 0x11D
const GF_EXP = new Uint8Array(512);
const GF_LOG = new Uint8Array(256);
(() => {
	let x = 1;
	for (let i = 0; i < 255; i++) {
		GF_EXP[i] = x;
		GF_LOG[x] = i;
		x <<= 1;
		if (x & 0x100) x ^= 0x11d;
	}
	for (let i = 255; i < 512; i++) {
		GF_EXP[i] = GF_EXP[i - 255];
	}
})();

function gfMul(a: number, b: number): number {
	if (a === 0 || b === 0) return 0;
	return GF_EXP[GF_LOG[a] + GF_LOG[b]];
}

function rsGeneratorPoly(ecCount: number): Uint8Array {
	let poly = new Uint8Array([1]);
	for (let i = 0; i < ecCount; i++) {
		const next = new Uint8Array(poly.length + 1);
		const factor = GF_EXP[i];
		for (let j = 0; j < poly.length; j++) {
			next[j] ^= poly[j];
			next[j + 1] ^= gfMul(poly[j], factor);
		}
		poly = next;
	}
	return poly;
}

function rsEncode(data: Uint8Array, ecCount: number): Uint8Array {
	const gen = rsGeneratorPoly(ecCount);
	const res = new Uint8Array(ecCount);
	for (let i = 0; i < data.length; i++) {
		const factor = data[i] ^ res[0];
		res.copyWithin(0, 1);
		res[ecCount - 1] = 0;
		if (factor !== 0) {
			for (let j = 0; j < ecCount; j++) {
				res[j] ^= gfMul(gen[j + 1], factor);
			}
		}
	}
	return res;
}

function selectSpec(byteLen: number): QrVersionSpec {
	for (const spec of VERSION_SPECS) {
		if (byteLen + 2 <= spec.dataCodewords) {
			return spec;
		}
	}
	throw new Error(`QR payload too long (${byteLen} bytes > 230 byte limit)`);
}

function buildCodewords(bytes: Uint8Array, spec: QrVersionSpec): number[] {
	const bits: number[] = [];
	const pushBits = (val: number, count: number) => {
		for (let i = count - 1; i >= 0; i--) {
			bits.push((val >>> i) & 1);
		}
	};

	// Byte mode indicator (0100) + 8-bit length (valid for versions 1..9)
	pushBits(0b0100, 4);
	pushBits(bytes.length, 8);
	for (const b of bytes) pushBits(b, 8);

	const totalDataBits = spec.dataCodewords * 8;
	const terminatorLen = Math.min(4, totalDataBits - bits.length);
	pushBits(0, terminatorLen);
	while (bits.length % 8 !== 0) bits.push(0);

	const dataBytes: number[] = [];
	for (let i = 0; i < bits.length; i += 8) {
		let v = 0;
		for (let j = 0; j < 8; j++) v = (v << 1) | bits[i + j];
		dataBytes.push(v);
	}
	const padBytes = [0xec, 0x11];
	let padIdx = 0;
	while (dataBytes.length < spec.dataCodewords) {
		dataBytes.push(padBytes[padIdx % 2]);
		padIdx++;
	}

	const blockDataLen = Math.floor(spec.dataCodewords / spec.blocks);
	const dataBlocks: Uint8Array[] = [];
	const ecBlocks: Uint8Array[] = [];
	for (let b = 0; b < spec.blocks; b++) {
		const slice = Uint8Array.from(
			dataBytes.slice(b * blockDataLen, (b + 1) * blockDataLen)
		);
		dataBlocks.push(slice);
		ecBlocks.push(rsEncode(slice, spec.ecPerBlock));
	}

	const out: number[] = [];
	for (let i = 0; i < blockDataLen; i++) {
		for (let b = 0; b < spec.blocks; b++) out.push(dataBlocks[b][i]);
	}
	for (let i = 0; i < spec.ecPerBlock; i++) {
		for (let b = 0; b < spec.blocks; b++) out.push(ecBlocks[b][i]);
	}
	return out;
}

function bchFormatBits(mask: number): number {
	const data = (0b01 << 3) | mask; // ECC Level L = 01
	let d = data << 10;
	const gen = 0x537;
	for (let i = 14; i >= 10; i--) {
		if ((d >>> i) & 1) d ^= gen << (i - 10);
	}
	return ((data << 10) | d) ^ 0x5412;
}

function bchVersionBits(version: number): number {
	let d = version << 12;
	const gen = 0x1f25;
	for (let i = 17; i >= 12; i--) {
		if ((d >>> i) & 1) d ^= gen << (i - 12);
	}
	return (version << 12) | d;
}

function placePatterns(spec: QrVersionSpec): {
	modules: Uint8Array[];
	isFunction: Uint8Array[];
} {
	const n = spec.size;
	const modules = Array.from({ length: n }, () => new Uint8Array(n));
	const isFunction = Array.from({ length: n }, () => new Uint8Array(n));

	const setFunc = (r: number, c: number, dark: boolean) => {
		if (r < 0 || c < 0 || r >= n || c >= n) return;
		modules[r][c] = dark ? 1 : 0;
		isFunction[r][c] = 1;
	};

	const drawFinder = (top: number, left: number) => {
		for (let dy = -1; dy <= 7; dy++) {
			for (let dx = -1; dx <= 7; dx++) {
				const r = top + dy;
				const c = left + dx;
				if (r < 0 || c < 0 || r >= n || c >= n) continue;
				const inOuter = dy >= 0 && dy <= 6 && dx >= 0 && dx <= 6;
				const onBorder = dy === 0 || dy === 6 || dx === 0 || dx === 6;
				const inInner = dy >= 2 && dy <= 4 && dx >= 2 && dx <= 4;
				setFunc(r, c, inOuter && (onBorder || inInner));
			}
		}
	};

	drawFinder(0, 0);
	drawFinder(0, n - 7);
	drawFinder(n - 7, 0);

	// Timing strips
	for (let i = 8; i < n - 8; i++) {
		setFunc(6, i, i % 2 === 0);
		setFunc(i, 6, i % 2 === 0);
	}

	// Alignment patterns
	for (const cy of spec.align) {
		for (const cx of spec.align) {
			if (isFunction[cy][cx]) continue;
			for (let dy = -2; dy <= 2; dy++) {
				for (let dx = -2; dx <= 2; dx++) {
					const dark = Math.max(Math.abs(dy), Math.abs(dx)) !== 1;
					setFunc(cy + dy, cx + dx, dark);
				}
			}
		}
	}

	// Dark module + format placeholders
	setFunc(n - 8, 8, true);
	for (let i = 0; i <= 8; i++) {
		if (i !== 6) {
			isFunction[8][i] = 1;
			isFunction[i][8] = 1;
		}
	}
	for (let i = 0; i < 8; i++) {
		isFunction[8][n - 1 - i] = 1;
		if (i < 7) isFunction[n - 1 - i][8] = 1;
	}

	// Version info for versions >= 7
	if (spec.version >= 7) {
		const vBits = bchVersionBits(spec.version);
		for (let i = 0; i < 18; i++) {
			const dark = ((vBits >>> i) & 1) === 1;
			const a = Math.floor(i / 3);
			const b = i % 3;
			setFunc(n - 11 + b, a, dark);
			setFunc(a, n - 11 + b, dark);
		}
	}

	return { modules, isFunction };
}

function applyMaskAndScore(
	base: Uint8Array[],
	isFunction: Uint8Array[],
	n: number,
	mask: number
): { grid: Uint8Array[]; penalty: number } {
	const grid = base.map((row) => Uint8Array.from(row));
	const maskBit = (r: number, c: number): boolean => {
		switch (mask) {
			case 0:
				return (r + c) % 2 === 0;
			case 1:
				return r % 2 === 0;
			case 2:
				return c % 3 === 0;
			case 3:
				return (r + c) % 3 === 0;
			case 4:
				return (Math.floor(r / 2) + Math.floor(c / 3)) % 2 === 0;
			case 5:
				return ((r * c) % 2) + ((r * c) % 3) === 0;
			case 6:
				return (((r * c) % 2) + ((r * c) % 3)) % 2 === 0;
			default:
				return (((r + c) % 2) + ((r * c) % 3)) % 2 === 0;
		}
	};

	for (let r = 0; r < n; r++) {
		for (let c = 0; c < n; c++) {
			if (!isFunction[r][c] && maskBit(r, c)) {
				grid[r][c] ^= 1;
			}
		}
	}

	// Write ISO/IEC 18004 format bits (MSB bit 14 -> LSB bit 0)
	const fmt = bchFormatBits(mask);
	for (let i = 0; i <= 5; i++) grid[8][i] = (fmt >>> (14 - i)) & 1;
	grid[8][7] = (fmt >>> 8) & 1;
	grid[8][8] = (fmt >>> 7) & 1;
	grid[7][8] = (fmt >>> 6) & 1;
	for (let r = 0; r <= 5; r++) grid[r][8] = (fmt >>> r) & 1;

	for (let i = 0; i < 7; i++) grid[n - 1 - i][8] = (fmt >>> (14 - i)) & 1;
	for (let i = 0; i < 8; i++) grid[8][n - 8 + i] = (fmt >>> (7 - i)) & 1;

	// Simplified balance + run penalty for choosing clean mask
	let penalty = 0;
	let darkCount = 0;
	for (let r = 0; r < n; r++) {
		let run = 1;
		for (let c = 0; c < n; c++) {
			if (grid[r][c]) darkCount++;
			if (c > 0 && grid[r][c] === grid[r][c - 1]) {
				run++;
				if (run === 5) penalty += 3;
				else if (run > 5) penalty += 1;
			} else {
				run = 1;
			}
		}
	}
	const ratio = Math.abs((darkCount * 100) / (n * n) - 50);
	penalty += Math.floor(ratio / 5) * 10;

	return { grid, penalty };
}

/**
 * Encodes `text` into a 2D boolean QR matrix (`true` = dark module).
 */
export function encodeQrMatrix(text: string): boolean[][] {
	const bytes = new TextEncoder().encode(text);
	const spec = selectSpec(bytes.length);
	const codewords = buildCodewords(bytes, spec);
	const { modules, isFunction } = placePatterns(spec);

	const n = spec.size;
	const dataBits: number[] = [];
	for (const cw of codewords) {
		for (let b = 7; b >= 0; b--) dataBits.push((cw >>> b) & 1);
	}

	let bitIdx = 0;
	let upward = true;
	for (let col = n - 1; col > 0; col -= 2) {
		if (col === 6) col--; // Skip vertical timing column
		for (let step = 0; step < n; step++) {
			const r = upward ? n - 1 - step : step;
			for (let offset = 0; offset < 2; offset++) {
				const c = col - offset;
				if (!isFunction[r][c]) {
					modules[r][c] = bitIdx < dataBits.length ? dataBits[bitIdx] : 0;
					bitIdx++;
				}
			}
		}
		upward = !upward;
	}

	let best = applyMaskAndScore(modules, isFunction, n, 0);
	for (let m = 1; m < 8; m++) {
		const candidate = applyMaskAndScore(modules, isFunction, n, m);
		if (candidate.penalty < best.penalty) best = candidate;
	}

	return best.grid.map((row) => Array.from(row, (v) => v === 1));
}

/**
 * Generates an SVG path string (`d="..."`) for all dark QR modules within a quiet zone.
 */
export function encodeQrSvg(text: string, quietZone = 2): { viewBoxSize: number; path: string } {
	const matrix = encodeQrMatrix(text);
	const n = matrix.length;
	const parts: string[] = [];
	for (let r = 0; r < n; r++) {
		for (let c = 0; c < n; c++) {
			if (matrix[r][c]) {
				parts.push(`M${c + quietZone},${r + quietZone}h1v1h-1z`);
			}
		}
	}
	return {
		viewBoxSize: n + quietZone * 2,
		path: parts.join('')
	};
}
