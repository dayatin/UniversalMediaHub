import 'dart:convert';
import 'dart:typed_data';

enum FileNodeType {
  file,
  directory;

  static FileNodeType fromString(String type) {
    return type.toLowerCase() == 'directory' || type.toLowerCase() == 'dir'
        ? FileNodeType.directory
        : FileNodeType.file;
  }

  String toJson() => name;
}

class FileNode {
  final String id;
  final String rootId;
  final String path;
  final String name;
  final FileNodeType type;
  final int sizeBytes;
  final String? mimeType;
  final DateTime modifiedAt;
  final String? blake3Hash;

  const FileNode({
    required this.id,
    required this.rootId,
    required this.path,
    required this.name,
    required this.type,
    required this.sizeBytes,
    this.mimeType,
    required this.modifiedAt,
    this.blake3Hash,
  });

  bool get isDirectory => type == FileNodeType.directory;

  factory FileNode.fromJson(Map<String, dynamic> json) {
    return FileNode(
      id: json['id'] as String? ?? json['path'] as String,
      rootId: json['root_id'] as String? ?? json['rootId'] as String? ?? '',
      path: json['path'] as String,
      name: json['name'] as String,
      type: FileNodeType.fromString((json['file_type'] ?? json['type'] ?? 'file') as String),
      sizeBytes: ((json['size_bytes'] ?? json['sizeBytes'] ?? 0) as num).toInt(),
      mimeType: json['mime_type'] as String? ?? json['mimeType'] as String?,
      modifiedAt: json['modified_epoch_secs'] != null
          ? DateTime.fromMillisecondsSinceEpoch(((json['modified_epoch_secs'] as num) * 1000).toInt(), isUtc: true)
          : (json['modified_at'] != null
              ? DateTime.parse(json['modified_at'] as String)
              : DateTime.now()),
      blake3Hash: json['blake3_hash'] as String? ?? json['blake3_hex'] as String? ?? json['blake3Hash'] as String?,
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'root_id': rootId,
        'path': path,
        'name': name,
        'type': type.toJson(),
        'size_bytes': sizeBytes,
        'mime_type': mimeType,
        'modified_at': modifiedAt.toIso8601String(),
        'blake3_hash': blake3Hash,
      };
}

class FileMetadata {
  final String rootId;
  final String path;
  final int sizeBytes;
  final String mimeType;
  final DateTime modifiedAt;
  final DateTime createdAt;
  final String blake3Hash;
  final bool isReadOnly;

  const FileMetadata({
    required this.rootId,
    required this.path,
    required this.sizeBytes,
    required this.mimeType,
    required this.modifiedAt,
    required this.createdAt,
    required this.blake3Hash,
    required this.isReadOnly,
  });

  factory FileMetadata.fromJson(Map<String, dynamic> json) {
    return FileMetadata(
      rootId: json['root_id'] as String? ?? json['rootId'] as String,
      path: json['path'] as String,
      sizeBytes: (json['size_bytes'] ?? json['sizeBytes'] ?? 0) as int,
      mimeType: json['mime_type'] as String? ?? json['mimeType'] as String? ?? 'application/octet-stream',
      modifiedAt: json['modified_at'] != null
          ? DateTime.parse(json['modified_at'] as String)
          : DateTime.now(),
      createdAt: json['created_at'] != null
          ? DateTime.parse(json['created_at'] as String)
          : DateTime.now(),
      blake3Hash: json['blake3_hash'] as String? ?? json['blake3Hash'] as String? ?? '',
      isReadOnly: json['is_read_only'] as bool? ?? json['isReadOnly'] as bool? ?? false,
    );
  }
}

class FileVersion {
  final String versionId;
  final int versionNumber;
  final int sizeBytes;
  final String blake3Hash;
  final DateTime archivedAt;

  const FileVersion({
    required this.versionId,
    required this.versionNumber,
    required this.sizeBytes,
    required this.blake3Hash,
    required this.archivedAt,
  });

  factory FileVersion.fromJson(Map<String, dynamic> json) {
    return FileVersion(
      versionId: json['version_id'] as String? ?? json['versionId'] as String,
      versionNumber: (json['version_number'] ?? json['versionNumber'] ?? 1) as int,
      sizeBytes: (json['size_bytes'] ?? json['sizeBytes'] ?? 0) as int,
      blake3Hash: json['blake3_hash'] as String? ?? json['blake3Hash'] as String,
      archivedAt: json['archived_at'] != null
          ? DateTime.parse(json['archived_at'] as String)
          : DateTime.now(),
    );
  }
}

class UploadChunkStatus {
  final String uploadId;
  final int chunkIndex;
  final int totalChunks;
  final int bytesUploaded;
  final int totalBytes;
  final double progressRatio;

  const UploadChunkStatus({
    required this.uploadId,
    required this.chunkIndex,
    required this.totalChunks,
    required this.bytesUploaded,
    required this.totalBytes,
    required this.progressRatio,
  });
}

class UploadInitResponse {
  final String uploadId;
  final String rootId;
  final String path;
  final int chunkSizeBytes;
  final int totalSizeBytes;

  const UploadInitResponse({
    required this.uploadId,
    required this.rootId,
    required this.path,
    required this.chunkSizeBytes,
    required this.totalSizeBytes,
  });

  factory UploadInitResponse.fromJson(Map<String, dynamic> json) {
    return UploadInitResponse(
      uploadId: (json['upload_id'] ?? json['uploadId'] ?? '') as String,
      rootId: (json['root_id'] ?? json['rootId'] ?? '') as String,
      path: (json['path'] ?? '') as String,
      chunkSizeBytes: ((json['chunk_size_bytes'] ?? json['chunkSizeBytes'] ?? 1048576) as num).toInt(),
      totalSizeBytes: ((json['total_size_bytes'] ?? json['totalSizeBytes'] ?? 0) as num).toInt(),
    );
  }
}

class UploadCommitResponse {
  final String path;
  final int sizeBytes;
  final String? blake3Hex;
  final int modifiedEpochSecs;

  const UploadCommitResponse({
    required this.path,
    required this.sizeBytes,
    this.blake3Hex,
    required this.modifiedEpochSecs,
  });

  factory UploadCommitResponse.fromJson(Map<String, dynamic> json) {
    return UploadCommitResponse(
      path: (json['path'] ?? '') as String,
      sizeBytes: ((json['size_bytes'] ?? json['sizeBytes'] ?? 0) as num).toInt(),
      blake3Hex: json['blake3_hex'] as String? ?? json['blake3Hex'] as String?,
      modifiedEpochSecs: ((json['modified_epoch_secs'] ?? json['modifiedEpochSecs'] ?? 0) as num).toInt(),
    );
  }
}

class ResumableDownloadChunk {
  final Uint8List bytes;
  final int startByte;
  final int totalBytes;
  final bool isComplete;

  const ResumableDownloadChunk({
    required this.bytes,
    required this.startByte,
    required this.totalBytes,
    required this.isComplete,
  });
}

class ServerShareLink {
  final String shareId;
  final String token;
  final String shareUrl;
  final String rootId;
  final String vfsPath;
  final String entryKind;
  final String targetName;
  final String? label;
  final bool hasPassword;
  final int? maxDownloads;
  final int downloadCount;
  final int? remainingDownloads;
  final int createdAtEpochSecs;
  final int? expiresAtEpochSecs;
  final int? revokedAtEpochSecs;
  final String status;

  const ServerShareLink({
    required this.shareId,
    required this.token,
    required this.shareUrl,
    required this.rootId,
    required this.vfsPath,
    required this.entryKind,
    required this.targetName,
    this.label,
    required this.hasPassword,
    this.maxDownloads,
    required this.downloadCount,
    this.remainingDownloads,
    required this.createdAtEpochSecs,
    this.expiresAtEpochSecs,
    this.revokedAtEpochSecs,
    required this.status,
  });

  bool get isActive => status == 'active';

  DateTime? get expiresAt => expiresAtEpochSecs != null
      ? DateTime.fromMillisecondsSinceEpoch(expiresAtEpochSecs! * 1000, isUtc: true)
      : null;

  factory ServerShareLink.fromJson(Map<String, dynamic> json) {
    return ServerShareLink(
      shareId: (json['share_id'] ?? json['shareId'] ?? '') as String,
      token: (json['token'] ?? '') as String,
      shareUrl: (json['share_url'] ?? json['shareUrl'] ?? '') as String,
      rootId: (json['root_id'] ?? json['rootId'] ?? '') as String,
      vfsPath: (json['vfs_path'] ?? json['vfsPath'] ?? '') as String,
      entryKind: (json['entry_kind'] ?? json['entryKind'] ?? 'file') as String,
      targetName: (json['target_name'] ?? json['targetName'] ?? '') as String,
      label: json['label'] as String?,
      hasPassword: json['has_password'] as bool? ?? json['hasPassword'] as bool? ?? false,
      maxDownloads: (json['max_downloads'] as num?)?.toInt() ?? (json['maxDownloads'] as num?)?.toInt(),
      downloadCount: ((json['download_count'] ?? json['downloadCount'] ?? 0) as num).toInt(),
      remainingDownloads:
          (json['remaining_downloads'] as num?)?.toInt() ?? (json['remainingDownloads'] as num?)?.toInt(),
      createdAtEpochSecs: ((json['created_at_epoch_secs'] ?? 0) as num).toInt(),
      expiresAtEpochSecs: (json['expires_at_epoch_secs'] as num?)?.toInt(),
      revokedAtEpochSecs: (json['revoked_at_epoch_secs'] as num?)?.toInt(),
      status: (json['status'] ?? 'active') as String,
    );
  }
}

class SyncChunkMeta {
  final int index;
  final int offset;
  final int len;
  final String blake3;

  const SyncChunkMeta({
    required this.index,
    required this.offset,
    required this.len,
    required this.blake3,
  });

  factory SyncChunkMeta.fromJson(Map<String, dynamic> json) {
    return SyncChunkMeta(
      index: ((json['index'] ?? 0) as num).toInt(),
      offset: ((json['offset'] ?? 0) as num).toInt(),
      len: ((json['len'] ?? 0) as num).toInt(),
      blake3: (json['blake3'] ?? '') as String,
    );
  }

  Map<String, dynamic> toJson() => {
        'index': index,
        'offset': offset,
        'len': len,
        'blake3': blake3,
      };
}

class SyncFileEntry {
  final String relPath;
  final int sizeBytes;
  final int modifiedEpochMs;
  final String fileBlake3;
  final int chunkSize;
  final List<SyncChunkMeta> chunks;

  const SyncFileEntry({
    required this.relPath,
    required this.sizeBytes,
    required this.modifiedEpochMs,
    required this.fileBlake3,
    required this.chunkSize,
    this.chunks = const [],
  });

  factory SyncFileEntry.fromJson(Map<String, dynamic> json) {
    final chunksRaw = json['chunks'] as List<dynamic>? ?? const [];
    return SyncFileEntry(
      relPath: (json['rel_path'] ?? json['relPath'] ?? '') as String,
      sizeBytes: ((json['size_bytes'] ?? json['sizeBytes'] ?? 0) as num).toInt(),
      modifiedEpochMs:
          ((json['modified_epoch_ms'] ?? json['modifiedEpochMs'] ?? 0) as num).toInt(),
      fileBlake3: (json['file_blake3'] ?? json['fileBlake3'] ?? '') as String,
      chunkSize: ((json['chunk_size'] ?? json['chunkSize'] ?? 65536) as num).toInt(),
      chunks: chunksRaw
          .map((c) => SyncChunkMeta.fromJson(c as Map<String, dynamic>))
          .toList(),
    );
  }
}

class SyncManifest {
  final String rootId;
  final String rootName;
  final String prefix;
  final int chunkSize;
  final int generatedAtSec;
  final String accessMode;
  final List<SyncFileEntry> files;

  const SyncManifest({
    required this.rootId,
    required this.rootName,
    required this.prefix,
    required this.chunkSize,
    required this.generatedAtSec,
    required this.accessMode,
    this.files = const [],
  });

  factory SyncManifest.fromJson(Map<String, dynamic> json) {
    final filesRaw = json['files'] as List<dynamic>? ?? const [];
    return SyncManifest(
      rootId: (json['root_id'] ?? json['rootId'] ?? '') as String,
      rootName: (json['root_name'] ?? json['rootName'] ?? '') as String,
      prefix: (json['prefix'] ?? '/') as String,
      chunkSize: ((json['chunk_size'] ?? json['chunkSize'] ?? 65536) as num).toInt(),
      generatedAtSec: ((json['generated_at_sec'] ?? json['generatedAtSec'] ?? 0) as num).toInt(),
      accessMode: (json['access_mode'] ?? json['accessMode'] ?? 'ReadWrite') as String,
      files: filesRaw
          .map((f) => SyncFileEntry.fromJson(f as Map<String, dynamic>))
          .toList(),
    );
  }
}

class SyncDeltaOp {
  final bool isReuse;
  final int sourceOffset;
  final int len;
  final String blake3;
  final Uint8List? inlineBytes;

  const SyncDeltaOp.reuseExisting({
    required this.sourceOffset,
    required this.len,
    required this.blake3,
  })  : isReuse = true,
        inlineBytes = null;

  SyncDeltaOp.inline({
    required Uint8List bytes,
    required this.blake3,
  })  : isReuse = false,
        sourceOffset = 0,
        len = bytes.length,
        inlineBytes = bytes;

  Map<String, dynamic> toJson() {
    if (isReuse) {
      return {
        'kind': 'reuse_existing',
        'source_offset': sourceOffset,
        'len': len,
        'blake3': blake3,
      };
    }
    return {
      'kind': 'inline',
      'len': len,
      'blake3': blake3,
      'data_base64': base64Encode(inlineBytes ?? const []),
    };
  }
}

class SyncDeltaUploadRequest {
  final String rootId;
  final String relPath;
  final int totalSizeBytes;
  final int chunkSize;
  final String? expectedBaseBlake3;
  final String finalBlake3;
  final String? deviceId;
  final List<SyncDeltaOp> ops;

  const SyncDeltaUploadRequest({
    required this.rootId,
    required this.relPath,
    required this.totalSizeBytes,
    required this.chunkSize,
    this.expectedBaseBlake3,
    required this.finalBlake3,
    this.deviceId,
    required this.ops,
  });

  Map<String, dynamic> toJson() => {
        'root_id': rootId,
        'rel_path': relPath,
        'total_size_bytes': totalSizeBytes,
        'chunk_size': chunkSize,
        'expected_base_blake3': ?expectedBaseBlake3,
        'final_blake3': finalBlake3,
        'device_id': ?deviceId,
        'ops': ops.map((o) => o.toJson()).toList(),
      };
}

class SyncDeltaUploadResponse {
  final String status;
  final String rootId;
  final String relPath;
  final String writtenPath;
  final String? conflictPath;
  final int bytesTransferred;
  final int bytesReused;
  final int totalSizeBytes;
  final double bandwidthSavingsPercent;
  final String fileBlake3;

  const SyncDeltaUploadResponse({
    required this.status,
    required this.rootId,
    required this.relPath,
    required this.writtenPath,
    this.conflictPath,
    required this.bytesTransferred,
    required this.bytesReused,
    required this.totalSizeBytes,
    required this.bandwidthSavingsPercent,
    required this.fileBlake3,
  });

  factory SyncDeltaUploadResponse.fromJson(Map<String, dynamic> json) {
    return SyncDeltaUploadResponse(
      status: (json['status'] ?? 'synced') as String,
      rootId: (json['root_id'] ?? '') as String,
      relPath: (json['rel_path'] ?? '') as String,
      writtenPath: (json['written_path'] ?? '') as String,
      conflictPath: json['conflict_path'] as String?,
      bytesTransferred: ((json['bytes_transferred'] ?? 0) as num).toInt(),
      bytesReused: ((json['bytes_reused'] ?? 0) as num).toInt(),
      totalSizeBytes: ((json['total_size_bytes'] ?? 0) as num).toInt(),
      bandwidthSavingsPercent:
          ((json['bandwidth_savings_percent'] ?? 0.0) as num).toDouble(),
      fileBlake3: (json['file_blake3'] ?? '') as String,
    );
  }
}

class SyncChunkData {
  final int index;
  final int offset;
  final int len;
  final String blake3;
  final Uint8List bytes;

  const SyncChunkData({
    required this.index,
    required this.offset,
    required this.len,
    required this.blake3,
    required this.bytes,
  });

  factory SyncChunkData.fromJson(Map<String, dynamic> json) {
    final b64 = (json['data_base64'] ?? '') as String;
    return SyncChunkData(
      index: ((json['index'] ?? 0) as num).toInt(),
      offset: ((json['offset'] ?? 0) as num).toInt(),
      len: ((json['len'] ?? 0) as num).toInt(),
      blake3: (json['blake3'] ?? '') as String,
      bytes: base64Decode(b64),
    );
  }
}

class SyncDeltaPullResponse {
  final String rootId;
  final String relPath;
  final int totalSizeBytes;
  final String fileBlake3;
  final int chunkSize;
  final int bytesTransferred;
  final List<SyncChunkData> chunks;

  const SyncDeltaPullResponse({
    required this.rootId,
    required this.relPath,
    required this.totalSizeBytes,
    required this.fileBlake3,
    required this.chunkSize,
    required this.bytesTransferred,
    required this.chunks,
  });

  factory SyncDeltaPullResponse.fromJson(Map<String, dynamic> json) {
    final chunksRaw = json['chunks'] as List<dynamic>? ?? const [];
    return SyncDeltaPullResponse(
      rootId: (json['root_id'] ?? '') as String,
      relPath: (json['rel_path'] ?? '') as String,
      totalSizeBytes: ((json['total_size_bytes'] ?? 0) as num).toInt(),
      fileBlake3: (json['file_blake3'] ?? '') as String,
      chunkSize: ((json['chunk_size'] ?? 65536) as num).toInt(),
      bytesTransferred: ((json['bytes_transferred'] ?? 0) as num).toInt(),
      chunks: chunksRaw
          .map((c) => SyncChunkData.fromJson(c as Map<String, dynamic>))
          .toList(),
    );
  }
}
