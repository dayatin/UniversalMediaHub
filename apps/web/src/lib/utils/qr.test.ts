import { describe, expect, it } from 'vitest';
import { encodeQrMatrix, encodeQrSvg } from './qr';

describe('ISO/IEC 18004 QR Encoder', () => {
	it('renders valid Version matrix with finder and timing patterns for UMH connect URIs', () => {
		const payload = 'umh://connect?url=https%3A%2F%2Fdaya.tail393c57.ts.net&code=ABCD-2345';
		const matrix = encodeQrMatrix(payload);
		const n = matrix.length;

		// Valid QR side length: 21 + 4*(v-1)
		expect((n - 21) % 4).toBe(0);
		expect(n).toBeGreaterThanOrEqual(29);

		// Top-left 7x7 finder outer border must be dark
		for (let i = 0; i < 7; i++) {
			expect(matrix[0][i]).toBe(true);
			expect(matrix[6][i]).toBe(true);
			expect(matrix[i][0]).toBe(true);
			expect(matrix[i][6]).toBe(true);
		}
		// Dark module always set at (n - 8, 8)
		expect(matrix[n - 8][8]).toBe(true);

		// Horizontal timing strip alternates starting dark at col 8
		expect(matrix[6][8]).toBe(true);
		expect(matrix[6][9]).toBe(false);
		expect(matrix[6][10]).toBe(true);

		const svg = encodeQrSvg(payload, 2);
		expect(svg.viewBoxSize).toBe(n + 4);
		expect(svg.path.startsWith('M')).toBe(true);
	});
});
