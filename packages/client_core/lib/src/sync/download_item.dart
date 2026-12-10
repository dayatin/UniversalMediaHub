enum DownloadStatus {
  pending,
  downloading,
  paused,
  completed,
  failed;

  String toJson() => name;

  static DownloadStatus fromString(String str) {
    switch (str.toLowerCase()) {
      case 'pending':
        return DownloadStatus.pending;
      case 'downloading':
        return DownloadStatus.downloading;
      case 'paused':
        return DownloadStatus.paused;
      case 'completed':
        return DownloadStatus.completed;
      case 'failed':
        return DownloadStatus.failed;
      default:
        return DownloadStatus.pending;
    }
  }
}

class OfflineDownloadItem {
  final String mediaId;
  final String title;
  final String? downloadUrl;
  final String mediaType;
  final String fileExtension;
  final int totalBytes;
  final int bytesDownloaded;
  final DownloadStatus status;
  final String targetFilePath;
  final String encryptionKeyHex;
  final bool encryptOnDevice;
  final int chunkSizeBytes;
  final String? errorMessage;
  final DateTime createdAt;

  const OfflineDownloadItem({
    required this.mediaId,
    required this.title,
    this.downloadUrl,
    this.mediaType = 'movie',
    this.fileExtension = 'mp4',
    required this.totalBytes,
    this.bytesDownloaded = 0,
    this.status = DownloadStatus.pending,
    required this.targetFilePath,
    required this.encryptionKeyHex,
    this.encryptOnDevice = true,
    this.chunkSizeBytes = 262144,
    this.errorMessage,
    required this.createdAt,
  });

  double get progressRatio {
    if (totalBytes <= 0) return 0.0;
    return (bytesDownloaded / totalBytes).clamp(0.0, 1.0);
  }

  OfflineDownloadItem copyWith({
    String? downloadUrl,
    String? mediaType,
    String? fileExtension,
    int? totalBytes,
    int? bytesDownloaded,
    DownloadStatus? status,
    String? targetFilePath,
    bool? encryptOnDevice,
    String? errorMessage,
    bool clearError = false,
  }) {
    return OfflineDownloadItem(
      mediaId: mediaId,
      title: title,
      downloadUrl: downloadUrl ?? this.downloadUrl,
      mediaType: mediaType ?? this.mediaType,
      fileExtension: fileExtension ?? this.fileExtension,
      totalBytes: totalBytes ?? this.totalBytes,
      bytesDownloaded: bytesDownloaded ?? this.bytesDownloaded,
      status: status ?? this.status,
      targetFilePath: targetFilePath ?? this.targetFilePath,
      encryptionKeyHex: encryptionKeyHex,
      encryptOnDevice: encryptOnDevice ?? this.encryptOnDevice,
      chunkSizeBytes: chunkSizeBytes,
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
      createdAt: createdAt,
    );
  }

  Map<String, dynamic> toJson() => {
        'media_id': mediaId,
        'title': title,
        'download_url': downloadUrl,
        'media_type': mediaType,
        'file_extension': fileExtension,
        'total_bytes': totalBytes,
        'bytes_downloaded': bytesDownloaded,
        'status': status.toJson(),
        'target_file_path': targetFilePath,
        'encryption_key_hex': encryptionKeyHex,
        'encrypt_on_device': encryptOnDevice,
        'chunk_size_bytes': chunkSizeBytes,
        'error_message': errorMessage,
        'created_at': createdAt.toIso8601String(),
      };

  factory OfflineDownloadItem.fromJson(Map<String, dynamic> json) {
    return OfflineDownloadItem(
      mediaId: json['media_id'] as String? ?? json['mediaId'] as String,
      title: json['title'] as String,
      downloadUrl: json['download_url'] as String? ?? json['downloadUrl'] as String?,
      mediaType: json['media_type'] as String? ?? json['mediaType'] as String? ?? 'movie',
      fileExtension: json['file_extension'] as String? ?? json['fileExtension'] as String? ?? 'mp4',
      totalBytes: (json['total_bytes'] ?? json['totalBytes'] ?? 0) as int,
      bytesDownloaded: (json['bytes_downloaded'] ?? json['bytesDownloaded'] ?? 0) as int,
      status: DownloadStatus.fromString(json['status'] as String? ?? 'pending'),
      targetFilePath: json['target_file_path'] as String? ?? json['targetFilePath'] as String,
      encryptionKeyHex: json['encryption_key_hex'] as String? ?? json['encryptionKeyHex'] as String,
      encryptOnDevice: json['encrypt_on_device'] as bool? ?? true,
      chunkSizeBytes: (json['chunk_size_bytes'] ?? 262144) as int,
      errorMessage: json['error_message'] as String? ?? json['errorMessage'] as String?,
      createdAt: json['created_at'] != null
          ? DateTime.parse(json['created_at'] as String)
          : DateTime.now(),
    );
  }
}
