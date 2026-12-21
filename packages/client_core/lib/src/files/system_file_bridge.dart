import 'dart:io';
import 'package:flutter/services.dart';
import 'package:path/path.dart' as p;

/// Result of a real OS file picker selection.
class PickedOsFile {
  final String name;
  final Uint8List bytes;
  final String? localPath;
  final String? contentUri;
  final String? mimeType;

  const PickedOsFile({
    required this.name,
    required this.bytes,
    this.localPath,
    this.contentUri,
    this.mimeType,
  });
}

/// Cross-platform OS file and folder picker abstraction.
abstract class OsFilePicker {
  Future<PickedOsFile?> pickFile({int maxBytes = 128 * 1024 * 1024});
  Future<String?> pickDirectory();
}

/// Real OS file/folder picker using:
/// - Windows: Win32 `OpenFileDialog` / `FolderBrowserDialog` via PowerShell STA
/// - macOS: Native `osascript` `choose file` / `choose folder`
/// - Linux: `zenity` (with `kdialog` fallback)
/// - Android/iOS: `com.umh.mobile/background_backup` MethodChannel (`pickDocumentFile` / `pickSafDirectory`)
class SystemOsFilePicker implements OsFilePicker {
  static const MethodChannel _mobileChannel =
      MethodChannel('com.umh.mobile/background_backup');

  const SystemOsFilePicker();

  @override
  Future<PickedOsFile?> pickFile({int maxBytes = 128 * 1024 * 1024}) async {
    if (Platform.isAndroid || Platform.isIOS) {
      return _pickMobileDocumentFile(maxBytes: maxBytes);
    }
    final selectedPath = await _pickDesktopFilePath();
    if (selectedPath == null || selectedPath.isEmpty) return null;
    final file = File(selectedPath);
    if (!await file.exists()) return null;
    final stat = await file.stat();
    if (stat.size > maxBytes) return null;
    final bytes = await file.readAsBytes();
    final name = p.basename(selectedPath);
    const bridge = SystemFileBridge();
    return PickedOsFile(
      name: bridge.sanitizeFileName(name),
      bytes: bytes,
      localPath: selectedPath,
      mimeType: bridge.guessMimeType(name),
    );
  }

  @override
  Future<String?> pickDirectory() async {
    if (Platform.isAndroid || Platform.isIOS) {
      try {
        final raw = await _mobileChannel.invokeMethod<Map<dynamic, dynamic>>(
          'pickSafDirectory',
        );
        return raw?['uri']?.toString();
      } on MissingPluginException {
        return null;
      } on PlatformException {
        return null;
      }
    }
    return _pickDesktopDirectoryPath();
  }

  Future<PickedOsFile?> _pickMobileDocumentFile({required int maxBytes}) async {
    try {
      final raw = await _mobileChannel.invokeMethod<Map<dynamic, dynamic>>(
        'pickDocumentFile',
        {'maxBytes': maxBytes},
      );
      if (raw == null) return null;
      final bytes = raw['bytes'];
      if (bytes is! Uint8List) return null;
      final rawName = (raw['name'] ?? 'upload.bin').toString();
      const bridge = SystemFileBridge();
      return PickedOsFile(
        name: bridge.sanitizeFileName(rawName),
        bytes: bytes,
        contentUri: raw['uri']?.toString(),
        mimeType: raw['mimeType']?.toString() ?? bridge.guessMimeType(rawName),
      );
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  Future<String?> _pickDesktopFilePath() async {
    try {
      if (Platform.isWindows) {
        final res = await Process.run('powershell', [
          '-NoProfile',
          '-Sta',
          '-Command',
          'Add-Type -AssemblyName System.Windows.Forms; '
              '\$d = New-Object System.Windows.Forms.OpenFileDialog; '
              '\$d.Title = "Select file to upload to Universal Media Hub"; '
              'if (\$d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output \$d.FileName }',
        ]);
        if (res.exitCode == 0) {
          final out = res.stdout.toString().trim();
          return out.isEmpty ? null : out;
        }
        return null;
      }
      if (Platform.isMacOS) {
        final res = await Process.run('osascript', [
          '-e',
          'POSIX path of (choose file with prompt "Select file to upload to Universal Media Hub")',
        ]);
        if (res.exitCode == 0) {
          final out = res.stdout.toString().trim();
          return out.isEmpty ? null : out;
        }
        return null;
      }
      if (Platform.isLinux) {
        for (final cmd in [
          ['zenity', '--file-selection', '--title=Select file to upload'],
          ['kdialog', '--getopenfilename', '.'],
        ]) {
          try {
            final res = await Process.run(cmd.first, cmd.sublist(1));
            if (res.exitCode == 0) {
              final out = res.stdout.toString().trim();
              if (out.isNotEmpty) return out;
            }
          } catch (_) {
            // Try next desktop dialog helper.
          }
        }
      }
    } catch (_) {
      return null;
    }
    return null;
  }

  Future<String?> _pickDesktopDirectoryPath() async {
    try {
      if (Platform.isWindows) {
        final res = await Process.run('powershell', [
          '-NoProfile',
          '-Sta',
          '-Command',
          'Add-Type -AssemblyName System.Windows.Forms; '
              '\$d = New-Object System.Windows.Forms.FolderBrowserDialog; '
              '\$d.Description = "Select folder for Universal Media Hub"; '
              'if (\$d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output \$d.SelectedPath }',
        ]);
        if (res.exitCode == 0) {
          final out = res.stdout.toString().trim();
          return out.isEmpty ? null : out;
        }
        return null;
      }
      if (Platform.isMacOS) {
        final res = await Process.run('osascript', [
          '-e',
          'POSIX path of (choose folder with prompt "Select folder for Universal Media Hub")',
        ]);
        if (res.exitCode == 0) {
          final out = res.stdout.toString().trim();
          return out.isEmpty ? null : out;
        }
        return null;
      }
      if (Platform.isLinux) {
        for (final cmd in [
          ['zenity', '--file-selection', '--directory', '--title=Select folder'],
          ['kdialog', '--getexistingdirectory', '.'],
        ]) {
          try {
            final res = await Process.run(cmd.first, cmd.sublist(1));
            if (res.exitCode == 0) {
              final out = res.stdout.toString().trim();
              if (out.isNotEmpty) return out;
            }
          } catch (_) {}
        }
      }
    } catch (_) {
      return null;
    }
    return null;
  }
}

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
