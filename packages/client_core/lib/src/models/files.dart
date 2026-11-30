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
