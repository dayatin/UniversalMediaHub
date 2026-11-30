import 'dart:convert';
import 'dart:typed_data';
import 'package:http/http.dart' as http;
import '../api/api_client.dart';

enum PreviewType {
  image,
  video,
  audio,
  pdf,
  text,
  code,
  unsupported,
}

class TextPreviewContent {
  final String text;
  final String language;
  final bool isTruncated;
  final int totalBytes;

  const TextPreviewContent({
    required this.text,
    required this.language,
    required this.isTruncated,
    required this.totalBytes,
  });
}

class MediaPreviewEngine {
  final ApiClient apiClient;

  const MediaPreviewEngine({required this.apiClient});

  PreviewType detectPreviewType(String filename, [String? mimeType]) {
    final lower = filename.toLowerCase();
    final ext = lower.contains('.') ? lower.split('.').last : '';

    if (['jpg', 'jpeg', 'png', 'gif', 'webp', 'bmp', 'svg'].contains(ext) ||
        (mimeType?.startsWith('image/') ?? false)) {
      return PreviewType.image;
    }

    if (['mp4', 'mkv', 'webm', 'mov', 'avi', 'ts', 'm4v'].contains(ext) ||
        (mimeType?.startsWith('video/') ?? false)) {
      return PreviewType.video;
    }

    if (['mp3', 'flac', 'aac', 'wav', 'ogg', 'm4a', 'opus'].contains(ext) ||
        (mimeType?.startsWith('audio/') ?? false)) {
      return PreviewType.audio;
    }

    if (ext == 'pdf' || mimeType == 'application/pdf') {
      return PreviewType.pdf;
    }

    if ([
      'rs', 'dart', 'js', 'ts', 'jsx', 'tsx', 'py', 'json', 'yaml', 'yml',
      'toml', 'html', 'css', 'scss', 'sql', 'sh', 'bash', 'c', 'cpp', 'h',
      'xml', 'proto'
    ].contains(ext)) {
      return PreviewType.code;
    }

    if (['txt', 'md', 'log', 'csv', 'ini', 'cfg', 'env'].contains(ext) ||
        (mimeType?.startsWith('text/') ?? false)) {
      return PreviewType.text;
    }

    return PreviewType.unsupported;
  }

  String getFileStreamUrl(String rootId, String path) {
    final encodedRoot = Uri.encodeComponent(rootId);
    final encodedPath = Uri.encodeComponent(path);
    return '${apiClient.baseUrl}/api/v1/files/download?root_id=$encodedRoot&path=$encodedPath';
  }

  Future<TextPreviewContent> loadTextPreview(
    String rootId,
    String path, {
    int maxBytes = 65536, // 64 KB preview window
  }) async {
    final url = getFileStreamUrl(rootId, path);
    final headers = <String, String>{
      'Range': 'bytes=0-${maxBytes - 1}',
    };
    if (apiClient.accessToken != null) {
      headers['Authorization'] = 'Bearer ${apiClient.accessToken}';
    }

    final response = await http.get(Uri.parse(url), headers: headers);
    final isPartial = response.statusCode == 206;
    final bytes = response.bodyBytes;

    final decoded = utf8.decode(bytes, allowMalformed: true);
    final ext = path.contains('.') ? path.split('.').last.toLowerCase() : 'text';
    final lang = _mapExtensionToLanguage(ext);

    return TextPreviewContent(
      text: decoded,
      language: lang,
      isTruncated: isPartial || bytes.length >= maxBytes,
      totalBytes: bytes.length,
    );
  }

  Future<Uint8List> loadThumbnailBytes(
    String rootId,
    String path, {
    int maxBytes = 262144, // 256 KB max for image preview
  }) async {
    final url = getFileStreamUrl(rootId, path);
    final headers = <String, String>{};
    if (apiClient.accessToken != null) {
      headers['Authorization'] = 'Bearer ${apiClient.accessToken}';
    }

    final response = await http.get(Uri.parse(url), headers: headers);
    if (response.statusCode >= 200 && response.statusCode < 300) {
      return response.bodyBytes;
    }
    throw Exception('Failed to load image preview: HTTP ${response.statusCode}');
  }

  static String _mapExtensionToLanguage(String ext) {
    switch (ext) {
      case 'dart':
        return 'dart';
      case 'rs':
        return 'rust';
      case 'py':
        return 'python';
      case 'js':
      case 'jsx':
        return 'javascript';
      case 'ts':
      case 'tsx':
        return 'typescript';
      case 'json':
        return 'json';
      case 'yaml':
      case 'yml':
        return 'yaml';
      case 'toml':
        return 'toml';
      case 'html':
        return 'html';
      case 'css':
      case 'scss':
        return 'css';
      case 'sql':
        return 'sql';
      case 'sh':
      case 'bash':
        return 'bash';
      case 'md':
        return 'markdown';
      default:
        return 'plaintext';
    }
  }
}
