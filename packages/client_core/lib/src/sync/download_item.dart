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
  final int totalBytes;
  final int bytesDownloaded;
  final DownloadStatus status;
  final String targetFilePath;
  final String encryptionKeyHex;
  final String? errorMessage;
  final DateTime createdAt;

  const OfflineDownloadItem({
    required this.mediaId,
    required this.title,
    required this.totalBytes,
    this.bytesDownloaded = 0,
    this.status = DownloadStatus.pending,
    required this.targetFilePath,
    required this.encryptionKeyHex,
    this.errorMessage,
    required this.createdAt,
  });

  double get progressRatio {
    if (totalBytes <= 0) return 0.0;
    return (bytesDownloaded / totalBytes).clamp(0.0, 1.0);
  }

  OfflineDownloadItem copyWith({
    int? bytesDownloaded,
    DownloadStatus? status,
    String? errorMessage,
  }) {
    return OfflineDownloadItem(
      mediaId: mediaId,
      title: title,
      totalBytes: totalBytes,
      bytesDownloaded: bytesDownloaded ?? this.bytesDownloaded,
      status: status ?? this.status,
      targetFilePath: targetFilePath,
      encryptionKeyHex: encryptionKeyHex,
      errorMessage: errorMessage ?? this.errorMessage,
      createdAt: createdAt,
    );
  }

  Map<String, dynamic> toJson() => {
        'media_id': mediaId,
        'title': title,
        'total_bytes': totalBytes,
        'bytes_downloaded': bytesDownloaded,
        'status': status.toJson(),
        'target_file_path': targetFilePath,
        'encryption_key_hex': encryptionKeyHex,
        'error_message': errorMessage,
        'created_at': createdAt.toIso8601String(),
      };

  factory OfflineDownloadItem.fromJson(Map<String, dynamic> json) {
    return OfflineDownloadItem(
      mediaId: json['media_id'] as String? ?? json['mediaId'] as String,
      title: json['title'] as String,
      totalBytes: (json['total_bytes'] ?? json['totalBytes'] ?? 0) as int,
      bytesDownloaded: (json['bytes_downloaded'] ?? json['bytesDownloaded'] ?? 0) as int,
      status: DownloadStatus.fromString(json['status'] as String? ?? 'pending'),
      targetFilePath: json['target_file_path'] as String? ?? json['targetFilePath'] as String,
      encryptionKeyHex: json['encryption_key_hex'] as String? ?? json['encryptionKeyHex'] as String,
      errorMessage: json['error_message'] as String? ?? json['errorMessage'] as String?,
      createdAt: json['created_at'] != null
          ? DateTime.parse(json['created_at'] as String)
          : DateTime.now(),
    );
  }
}
