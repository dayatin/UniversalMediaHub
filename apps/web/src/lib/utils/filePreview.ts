/**
 * File preview classification and safe text/Markdown block parser utilities (`Subphase 5.1.1`).
 */

export type FilePreviewKind = 'pdf' | 'markdown' | 'code' | 'image' | 'audio' | 'video' | 'unsupported';

const CODE_AND_TEXT_EXTENSIONS = new Set([
	'txt',
	'log',
	'json',
	'xml',
	'csv',
	'yaml',
	'yml',
	'toml',
	'ini',
	'conf',
	'env',
	'rs',
	'ts',
	'tsx',
	'js',
	'jsx',
	'mjs',
	'cjs',
	'svelte',
	'py',
	'go',
	'java',
	'c',
	'cpp',
	'h',
	'hpp',
	'html',
	'htm',
	'css',
	'scss',
	'sql',
	'sh',
	'ps1',
	'bat',
	'nfo',
	'vtt',
	'srt',
	'ass'
]);

/**
 * Classifies a file into its inline preview renderer based on extension and MIME type.
 */
export function classifyPreviewKind(fileName: string, mimeType?: string | null): FilePreviewKind {
	const ext = fileName.includes('.') ? fileName.split('.').pop()?.toLowerCase() ?? '' : '';
	const mime = (mimeType ?? '').toLowerCase();

	if (ext === 'pdf' || mime === 'application/pdf') return 'pdf';
	if (ext === 'md' || ext === 'markdown' || mime === 'text/markdown') return 'markdown';
	if (
		['jpg', 'jpeg', 'png', 'gif', 'webp', 'bmp', 'svg'].includes(ext) ||
		mime.startsWith('image/')
	) {
		return 'image';
	}
	if (
		['mp3', 'flac', 'wav', 'm4a', 'ogg', 'oga', 'opus', 'aac'].includes(ext) ||
		mime.startsWith('audio/')
	) {
		return 'audio';
	}
	if (['mp4', 'webm', 'mov', 'm4v'].includes(ext) || mime.startsWith('video/')) {
		return 'video';
	}
	if (
		CODE_AND_TEXT_EXTENSIONS.has(ext) ||
		mime.startsWith('text/') ||
		mime === 'application/json' ||
		mime === 'application/xml' ||
		mime === 'application/javascript' ||
		mime === 'application/typescript'
	) {
		return 'code';
	}
	return 'unsupported';
}

export type MarkdownBlock =
	| { type: 'h1' | 'h2' | 'h3'; text: string }
	| { type: 'code'; lang: string; content: string }
	| { type: 'list'; items: string[] }
	| { type: 'quote'; text: string }
	| { type: 'paragraph'; text: string };

/**
 * Parses Markdown text into safe structured UI blocks (rendered without `{@html}` to eliminate XSS).
 */
export function parseMarkdownBlocks(source: string): MarkdownBlock[] {
	const lines = source.replace(/\r\n/g, '\n').split('\n');
	const blocks: MarkdownBlock[] = [];
	let i = 0;

	while (i < lines.length) {
		const line = lines[i];
		if (!line.trim()) {
			i++;
			continue;
		}
		if (line.startsWith('```')) {
			const lang = line.slice(3).trim();
			const codeLines: string[] = [];
			i++;
			while (i < lines.length && !lines[i].startsWith('```')) {
				codeLines.push(lines[i]);
				i++;
			}
			i++;
			blocks.push({ type: 'code', lang, content: codeLines.join('\n') });
			continue;
		}
		if (line.startsWith('### ')) {
			blocks.push({ type: 'h3', text: line.slice(4).trim() });
			i++;
			continue;
		}
		if (line.startsWith('## ')) {
			blocks.push({ type: 'h2', text: line.slice(3).trim() });
			i++;
			continue;
		}
		if (line.startsWith('# ')) {
			blocks.push({ type: 'h1', text: line.slice(2).trim() });
			i++;
			continue;
		}
		if (line.startsWith('> ')) {
			blocks.push({ type: 'quote', text: line.slice(2).trim() });
			i++;
			continue;
		}
		if (/^[-*+]\s+/.test(line)) {
			const items: string[] = [];
			while (i < lines.length && /^[-*+]\s+/.test(lines[i])) {
				items.push(lines[i].replace(/^[-*+]\s+/, '').trim());
				i++;
			}
			blocks.push({ type: 'list', items });
			continue;
		}
		const paraLines: string[] = [line.trim()];
		i++;
		while (
			i < lines.length &&
			lines[i].trim() !== '' &&
			!lines[i].startsWith('#') &&
			!lines[i].startsWith('```') &&
			!lines[i].startsWith('> ') &&
			!/^[-*+]\s+/.test(lines[i])
		) {
			paraLines.push(lines[i].trim());
			i++;
		}
		blocks.push({ type: 'paragraph', text: paraLines.join(' ') });
	}

	return blocks;
}
