import 'dart:async';
import 'dart:math';
import 'dart:typed_data';
import '../api/api_client.dart';

enum ResumableDownloadStatus {
  idle,
  downloading,
  paused,
  completed,
  cancelled,
  error,
}

class ResumableDownloadProgress {
  final String taskId;
  final ResumableDownloadStatus status;
  final int bytesDownloaded;
  final int totalBytes;
  final double fraction;
  final double speedBytesPerSec;
  final String? errorMessage;

  const ResumableDownloadProgress({
    required this.taskId,
    required this.status,
    required this.bytesDownloaded,
    required this.totalBytes,
    required this.fraction,
    required this.speedBytesPerSec,
    this.errorMessage,
  });

  ResumableDownloadProgress copyWith({
    ResumableDownloadStatus? status,
    int? bytesDownloaded,
    int? totalBytes,
    double? fraction,
    double? speedBytesPerSec,
    String? errorMessage,
  }) {
    return ResumableDownloadProgress(
      taskId: taskId,
      status: status ?? this.status,
      bytesDownloaded: bytesDownloaded ?? this.bytesDownloaded,
      totalBytes: totalBytes ?? this.totalBytes,
      fraction: fraction ?? this.fraction,
      speedBytesPerSec: speedBytesPerSec ?? this.speedBytesPerSec,
      errorMessage: errorMessage ?? this.errorMessage,
    );
  }
}

class ResumableDownloader {
  final ApiClient apiClient;
  final String taskId;
  final String rootId;
  final String path;
  final int expectedTotalBytes;
  final int chunkSizeBytes;

  final BytesBuilder _buffer = BytesBuilder(copy: false);
  bool _isPaused = false;
  bool _isCancelled = false;
  int _totalBytes = 0;

  final StreamController<ResumableDownloadProgress> _progressController =
      StreamController<ResumableDownloadProgress>.broadcast();

  late ResumableDownloadProgress _progress;

  ResumableDownloader({
    required this.apiClient,
    required this.taskId,
    required this.rootId,
    required this.path,
    this.expectedTotalBytes = 0,
    this.chunkSizeBytes = 524288,
  }) {
    _totalBytes = expectedTotalBytes;
    _progress = ResumableDownloadProgress(
      taskId: taskId,
      status: ResumableDownloadStatus.idle,
      bytesDownloaded: 0,
      totalBytes: expectedTotalBytes,
      fraction: 0.0,
      speedBytesPerSec: 0.0,
    );
  }

  Stream<ResumableDownloadProgress> get progressStream => _progressController.stream;
  ResumableDownloadProgress get currentProgress => _progress;
  int get bytesDownloaded => _buffer.length;

  Future<Uint8List> start() async {
    _isPaused = false;
    _isCancelled = false;
    _emit(_progress.copyWith(status: ResumableDownloadStatus.downloading));
    return _downloadLoop();
  }

  void pause() {
    if (_progress.status == ResumableDownloadStatus.downloading) {
      _isPaused = true;
      _emit(_progress.copyWith(status: ResumableDownloadStatus.paused, speedBytesPerSec: 0.0));
    }
  }

  Future<Uint8List> resume() async {
    _isPaused = false;
    _isCancelled = false;
    _emit(_progress.copyWith(status: ResumableDownloadStatus.downloading));
    return _downloadLoop();
  }

  void cancel() {
    _isCancelled = true;
    _isPaused = false;
    _emit(_progress.copyWith(status: ResumableDownloadStatus.cancelled, speedBytesPerSec: 0.0));
  }

  Future<Uint8List> _downloadLoop() async {
    final stopwatch = Stopwatch()..start();
    final initialBytes = _buffer.length;

    try {
      while (!_isPaused && !_isCancelled) {
        final startOffset = _buffer.length;
        if (_totalBytes > 0 && startOffset >= _totalBytes) {
          break;
        }
        final endOffset = _totalBytes > 0
            ? min(startOffset + chunkSizeBytes - 1, _totalBytes - 1)
            : startOffset + chunkSizeBytes - 1;

        final chunk = await apiClient.downloadFileRange(
          rootId: rootId,
          path: path,
          startByte: startOffset,
          endByte: endOffset,
        );

        if (_isCancelled) break;

        _buffer.add(chunk.bytes);
        if (chunk.totalBytes > 0) {
          _totalBytes = chunk.totalBytes;
        }

        final elapsedSec = max(stopwatch.elapsedMilliseconds / 1000.0, 0.001);
        final deltaBytes = _buffer.length - initialBytes;
        final fraction = _totalBytes > 0
            ? (_buffer.length / _totalBytes).clamp(0.0, 1.0)
            : (chunk.isComplete ? 1.0 : 0.0);

        _emit(
          _progress.copyWith(
            status: chunk.isComplete
                ? ResumableDownloadStatus.completed
                : (_isPaused
                    ? ResumableDownloadStatus.paused
                    : ResumableDownloadStatus.downloading),
            bytesDownloaded: _buffer.length,
            totalBytes: _totalBytes > 0 ? _totalBytes : _buffer.length,
            fraction: fraction,
            speedBytesPerSec: deltaBytes / elapsedSec,
          ),
        );

        if (chunk.isComplete || _buffer.length >= _totalBytes) {
          break;
        }
        await Future<void>.delayed(Duration.zero);
      }

      if (_isCancelled) {
        return Uint8List(0);
      }

      if (_isPaused) {
        return Uint8List.fromList(_buffer.toBytes());
      }

      final completedBytes = Uint8List.fromList(_buffer.toBytes());
      _emit(
        _progress.copyWith(
          status: ResumableDownloadStatus.completed,
          bytesDownloaded: completedBytes.length,
          totalBytes: completedBytes.length,
          fraction: 1.0,
        ),
      );
      return completedBytes;
    } catch (e) {
      if (!_isCancelled) {
        _emit(
          _progress.copyWith(
            status: ResumableDownloadStatus.error,
            errorMessage: e.toString(),
          ),
        );
      }
      rethrow;
    }
  }

  void _emit(ResumableDownloadProgress next) {
    _progress = next;
    if (!_progressController.isClosed) {
      _progressController.add(next);
    }
  }

  Future<void> dispose() async {
    await _progressController.close();
  }
}
