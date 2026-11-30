import 'dart:async';
import 'dart:math';
import 'dart:typed_data';
import '../api/api_client.dart';
import '../models/files.dart';

enum ChunkedUploadStatus {
  idle,
  initializing,
  uploading,
  paused,
  committed,
  aborted,
  error,
}

class ChunkedUploadProgress {
  final String uploadId;
  final ChunkedUploadStatus status;
  final int bytesUploaded;
  final int totalBytes;
  final int chunkSizeBytes;
  final int totalChunks;
  final Set<int> completedChunks;
  final double fraction;
  final double speedBytesPerSec;
  final String? errorMessage;

  const ChunkedUploadProgress({
    required this.uploadId,
    required this.status,
    required this.bytesUploaded,
    required this.totalBytes,
    required this.chunkSizeBytes,
    required this.totalChunks,
    required this.completedChunks,
    required this.fraction,
    required this.speedBytesPerSec,
    this.errorMessage,
  });

  ChunkedUploadProgress copyWith({
    String? uploadId,
    ChunkedUploadStatus? status,
    int? bytesUploaded,
    int? totalBytes,
    int? chunkSizeBytes,
    int? totalChunks,
    Set<int>? completedChunks,
    double? fraction,
    double? speedBytesPerSec,
    String? errorMessage,
  }) {
    return ChunkedUploadProgress(
      uploadId: uploadId ?? this.uploadId,
      status: status ?? this.status,
      bytesUploaded: bytesUploaded ?? this.bytesUploaded,
      totalBytes: totalBytes ?? this.totalBytes,
      chunkSizeBytes: chunkSizeBytes ?? this.chunkSizeBytes,
      totalChunks: totalChunks ?? this.totalChunks,
      completedChunks: completedChunks ?? this.completedChunks,
      fraction: fraction ?? this.fraction,
      speedBytesPerSec: speedBytesPerSec ?? this.speedBytesPerSec,
      errorMessage: errorMessage ?? this.errorMessage,
    );
  }
}

class ChunkedUploader {
  final ApiClient apiClient;
  final String rootId;
  final String targetPath;
  final Uint8List fileBytes;
  final int? preferredChunkSize;
  final String? expectedBlake3;
  final int maxConcurrency;

  String? _uploadId;
  int _chunkSizeBytes = 1048576; // 1 MB default
  int _totalChunks = 0;
  final Set<int> _completedChunks = <int>{};
  bool _isPaused = false;
  bool _isAborted = false;

  final StreamController<ChunkedUploadProgress> _progressController =
      StreamController<ChunkedUploadProgress>.broadcast();

  late ChunkedUploadProgress _progress;

  ChunkedUploader({
    required this.apiClient,
    required this.rootId,
    required this.targetPath,
    required this.fileBytes,
    this.preferredChunkSize,
    this.expectedBlake3,
    this.maxConcurrency = 3,
  }) {
    _progress = ChunkedUploadProgress(
      uploadId: '',
      status: ChunkedUploadStatus.idle,
      bytesUploaded: 0,
      totalBytes: fileBytes.length,
      chunkSizeBytes: preferredChunkSize ?? 1048576,
      totalChunks: 0,
      completedChunks: const {},
      fraction: 0.0,
      speedBytesPerSec: 0.0,
    );
  }

  Stream<ChunkedUploadProgress> get progressStream => _progressController.stream;
  ChunkedUploadProgress get currentProgress => _progress;
  String? get uploadId => _uploadId;
  bool get isPaused => _isPaused;
  bool get isAborted => _isAborted;

  Future<UploadCommitResponse> start() async {
    try {
      _updateProgress(_progress.copyWith(status: ChunkedUploadStatus.initializing));

      final initResponse = await apiClient.initUploadSession(
        rootId: rootId,
        path: targetPath,
        totalSizeBytes: fileBytes.length,
        expectedBlake3: expectedBlake3,
        chunkSizeBytes: preferredChunkSize,
      );

      _uploadId = initResponse.uploadId;
      _chunkSizeBytes = initResponse.chunkSizeBytes;
      _totalChunks = fileBytes.isEmpty ? 1 : (fileBytes.length / _chunkSizeBytes).ceil();

      _updateProgress(_progress.copyWith(
        uploadId: _uploadId,
        status: ChunkedUploadStatus.uploading,
        chunkSizeBytes: _chunkSizeBytes,
        totalChunks: _totalChunks,
      ));

      await _uploadAllChunks();

      if (_isAborted) {
        throw Exception('Upload was aborted by user');
      }

      final commitResponse = await apiClient.commitUploadSession(_uploadId!);

      _updateProgress(_progress.copyWith(
        status: ChunkedUploadStatus.committed,
        fraction: 1.0,
        bytesUploaded: fileBytes.length,
      ));

      return commitResponse;
    } catch (e) {
      if (!_isAborted) {
        _updateProgress(_progress.copyWith(
          status: ChunkedUploadStatus.error,
          errorMessage: e.toString(),
        ));
      }
      rethrow;
    }
  }

  void pause() {
    if (_progress.status == ChunkedUploadStatus.uploading) {
      _isPaused = true;
      _updateProgress(_progress.copyWith(status: ChunkedUploadStatus.paused));
    }
  }

  Future<UploadCommitResponse?> resume() async {
    if (_isPaused && _uploadId != null) {
      _isPaused = false;
      _updateProgress(_progress.copyWith(status: ChunkedUploadStatus.uploading));
      await _uploadAllChunks();

      if (!_isPaused && !_isAborted && _completedChunks.length == _totalChunks) {
        final commitResponse = await apiClient.commitUploadSession(_uploadId!);
        _updateProgress(_progress.copyWith(
          status: ChunkedUploadStatus.committed,
          fraction: 1.0,
          bytesUploaded: fileBytes.length,
        ));
        return commitResponse;
      }
    }
    return null;
  }

  Future<void> cancel() async {
    _isAborted = true;
    _isPaused = false;
    if (_uploadId != null) {
      try {
        await apiClient.abortUploadSession(_uploadId!);
      } catch (_) {}
    }
    _updateProgress(_progress.copyWith(status: ChunkedUploadStatus.aborted));
  }

  Future<void> _uploadAllChunks() async {
    final pendingChunks = <int>[];
    for (int i = 0; i < _totalChunks; i++) {
      if (!_completedChunks.contains(i)) {
        pendingChunks.add(i);
      }
    }

    final activeFutures = <Future<void>>[];
    final queue = List<int>.from(pendingChunks);

    final startTime = DateTime.now();
    int bytesAtStart = _completedChunks.length * _chunkSizeBytes;

    while (queue.isNotEmpty || activeFutures.isNotEmpty) {
      if (_isPaused || _isAborted) {
        await Future.wait(activeFutures);
        return;
      }

      while (queue.isNotEmpty && activeFutures.length < maxConcurrency && !_isPaused && !_isAborted) {
        final chunkIdx = queue.removeAt(0);
        final future = _uploadSingleChunk(chunkIdx).then((_) {
          final elapsedSec = DateTime.now().difference(startTime).inMilliseconds / 1000.0;
          final totalUploaded = min(
            fileBytes.length,
            _completedChunks.length * _chunkSizeBytes,
          );
          final speed = elapsedSec > 0 ? (totalUploaded - bytesAtStart) / elapsedSec : 0.0;

          _updateProgress(_progress.copyWith(
            bytesUploaded: totalUploaded,
            completedChunks: Set<int>.from(_completedChunks),
            fraction: fileBytes.isEmpty ? 1.0 : totalUploaded / fileBytes.length,
            speedBytesPerSec: max(0.0, speed),
          ));
        });

        activeFutures.add(future);
        future.whenComplete(() {
          activeFutures.remove(future);
        });
      }

      if (activeFutures.isNotEmpty) {
        await Future.any(activeFutures);
      }
    }
  }

  Future<void> _uploadSingleChunk(int chunkIndex) async {
    final offset = chunkIndex * _chunkSizeBytes;
    final end = min(offset + _chunkSizeBytes, fileBytes.length);
    final chunkBytes = fileBytes.sublist(offset, end);

    await apiClient.uploadChunk(
      uploadId: _uploadId!,
      chunkIndex: chunkIndex,
      offset: offset,
      bytes: chunkBytes,
    );

    _completedChunks.add(chunkIndex);
  }

  void _updateProgress(ChunkedUploadProgress newProgress) {
    _progress = newProgress;
    if (!_progressController.isClosed) {
      _progressController.add(newProgress);
    }
  }

  void dispose() {
    _progressController.close();
  }
}
