import 'dart:typed_data';

enum SystemStorageAccessType {
  desktopLocal,
  androidSaf,
  iosDocumentPicker,
}

class DroppedFileItem {
  final String name;
  final int sizeBytes;
  final String? mimeType;
  final Uint8List? bytes;
  final String? localFilePath;
  final String? contentUri; // For Android SAF content:// or iOS security bookmark

  const DroppedFileItem({
    required this.name,
    required this.sizeBytes,
    this.mimeType,
    this.bytes,
    this.localFilePath,
    this.contentUri,
  });
}

class SystemFileBridge {
  const SystemFileBridge();

  /// Validates a filename to prevent path traversal and injection attacks (`ADR-008`, `NFR-SEC-001`)
  bool isValidFileName(String name) {
    if (name.isEmpty || name.trim().isEmpty) return false;
    if (name.contains('/') || name.contains(r'\') || name.contains('\x00')) return false;
    if (name == '.' || name == '..') return false;
    // Disallow reserved names on Windows
    final upper = name.toUpperCase().split('.').first;
    const reserved = {'CON', 'PRN', 'AUX', 'NUL', 'COM1', 'COM2', 'COM3', 'COM4', 'LPT1', 'LPT2', 'LPT3'};
    if (reserved.contains(upper)) return false;
    return true;
  }

  /// Sanitizes a filename, replacing illegal characters with underscores
  String sanitizeFileName(String name) {
    var sanitized = name.replaceAll('..', '__');
    sanitized = sanitized.replaceAll(RegExp(r'[/\\?%*:|"<>]+'), '_').trim();
    if (sanitized.isEmpty || sanitized == '.' || sanitized == '..') {
      sanitized = 'file_${DateTime.now().millisecondsSinceEpoch}';
    }
    return sanitized;
  }

  /// Inferred human-readable file size formatting
  String formatFileSize(int bytes) {
    if (bytes <= 0) return '0 B';
    if (bytes < 1024) return '$bytes B';
    if (bytes < 1048576) return '${(bytes / 1024).toStringAsFixed(1)} KB';
    if (bytes < 1073741824) return '${(bytes / 1048576).toStringAsFixed(1)} MB';
    return '${(bytes / 1073741824).toStringAsFixed(2)} GB';
  }

  /// Inferred MIME type from filename extension
  String guessMimeType(String filename) {
    final lower = filename.toLowerCase();
    final ext = lower.contains('.') ? lower.split('.').last : '';

    switch (ext) {
      // Images
      case 'jpg':
      case 'jpeg':
        return 'image/jpeg';
      case 'png':
        return 'image/png';
      case 'gif':
        return 'image/gif';
      case 'webp':
        return 'image/webp';
      case 'svg':
        return 'image/svg+xml';

      // Video
      case 'mp4':
        return 'video/mp4';
      case 'mkv':
        return 'video/x-matroska';
      case 'webm':
        return 'video/webm';
      case 'mov':
        return 'video/quicktime';

      // Audio
      case 'mp3':
        return 'audio/mpeg';
      case 'flac':
        return 'audio/flac';
      case 'aac':
        return 'audio/aac';
      case 'wav':
        return 'audio/wav';
      case 'ogg':
        return 'audio/ogg';

      // Documents
      case 'pdf':
        return 'application/pdf';
      case 'txt':
        return 'text/plain';
      case 'json':
        return 'application/json';
      case 'zip':
        return 'application/zip';

      default:
        return 'application/octet-stream';
    }
  }
}
