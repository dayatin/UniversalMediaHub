import 'dart:async';
import 'dart:math';
import 'dart:typed_data';
import 'package:http/http.dart' as http;
import '../api/api_client.dart';
import 'blake3.dart';
import 'transfer_queue_manager.dart';

/// Unified transfer category covering uploads, HTTP Range downloads, and delta sync.
enum UnifiedTransferKind {
  upload,
  download,
  deltaSync,
}

/// Completed, failed, or cancelled transfer history entry.
class TransferHistoryEntry {
  final String taskId;
  final UnifiedTransferKind kind;
  final String rootId;
  final String path;
  final int totalBytes;
  final int transferredBytes;
  final TransferTaskStatus finalStatus;
  final String? verifiedBlake3;
  final int attempts;
  final DateTime startedAt;
  final DateTime completedAt;
  final String? errorMessage;

  const TransferHistoryEntry({
    required this.taskId,
    required this.kind,
    required this.rootId,
    required this.path,
    required this.totalBytes,
    required this.transferredBytes,
    required this.finalStatus,
    this.verifiedBlake3,
    this.attempts = 1,
    required this.startedAt,
    required this.completedAt,
    this.errorMessage,
  });
}

/// Token-bucket bandwidth limiter capping bytes/sec across client transfers.
class BandwidthTokenBucket {
  int? _limitBytesPerSec;
  double _availableTokens;
  DateTime _lastRefill;

  BandwidthTokenBucket({int? limitBytesPerSec})
      : _limitBytesPerSec = limitBytesPerSec,
        _availableTokens = (limitBytesPerSec ?? 0).toDouble(),
        _lastRefill = DateTime.now();

  int? get limitBytesPerSec => _limitBytesPerSec;

  void setLimit(int? bytesPerSec) {
    _limitBytesPerSec = bytesPerSec;
    _availableTokens = (bytesPerSec ?? 0).toDouble();
    _lastRefill = DateTime.now();
  }

  /// Consumes [bytes] and returns any required throttle wait duration.
  Duration consume(int bytes) {
    final rate = _limitBytesPerSec;
    if (rate == null || rate <= 0 || bytes <= 0) return Duration.zero;
    final now = DateTime.now();
    final elapsedSecs = now.difference(_lastRefill).inMicroseconds / 1000000.0;
    _lastRefill = now;
    _availableTokens = min(rate.toDouble(), _availableTokens + elapsedSecs * rate);
    _availableTokens -= bytes;
    if (_availableTokens >= 0) return Duration.zero;
    final waitMicros = ((-_availableTokens) / rate * 1000000.0).ceil();
    return Duration(microseconds: waitMicros);
  }
}

/// Unified client transfer engine coordinating chunked uploads, HTTP Range resumable
/// downloads, exponential backoff retries, BLAKE3 integrity verification, priority
/// scheduling, token-bucket bandwidth throttling, and transfer history.
class UnifiedTransferEngine {
  final ApiClient apiClient;
  final TransferQueueManager queue;
  final BandwidthTokenBucket bandwidthBucket;
  final int maxRetries;
  final int baseBackoffMs;
  final List<TransferHistoryEntry> _history = [];

  UnifiedTransferEngine({
    required this.apiClient,
    int maxConcurrentTransfers = 3,
    int? bandwidthLimitBytesPerSec,
    this.maxRetries = 3,
    this.baseBackoffMs = 100,
  })  : queue = TransferQueueManager(
          maxConcurrentTransfers: maxConcurrentTransfers,
          bandwidthLimitBytesPerSec: bandwidthLimitBytesPerSec,
        ),
        bandwidthBucket = BandwidthTokenBucket(
          limitBytesPerSec: bandwidthLimitBytesPerSec,
        );

  List<TransferHistoryEntry> get history => List.unmodifiable(_history);

  void setBandwidthLimit(int? bytesPerSec) {
    queue.setBandwidthLimit(bytesPerSec);
    bandwidthBucket.setLimit(bytesPerSec);
  }

  /// Executes a chunked, BLAKE3-verified, throttled upload with exponential backoff retries.
  Future<TransferHistoryEntry> executeUpload({
    required String taskId,
    required String rootId,
    required String remotePath,
    required Uint8List bytes,
    TransferPriority priority = TransferPriority.normal,
  }) async {
    final startedAt = DateTime.now();
    final expectedHash = blake3Hex(bytes).toLowerCase();
    queue.enqueue(
      TransferQueueItem(
        taskId: taskId,
        direction: TransferDirection.upload,
        rootId: rootId,
        path: remotePath,
        totalBytes: bytes.length,
        priority: priority,
        createdAt: startedAt,
      ),
    );

    var attempts = 0;
    try {
      final session = await _withRetry(
        () => apiClient.initUploadSession(
          rootId: rootId,
          path: remotePath,
          totalSizeBytes: bytes.length,
          expectedBlake3: expectedHash,
        ),
        onAttempt: (a) => attempts = a,
      );

      final chunkSize = max(1, session.chunkSizeBytes);
      var offset = 0;
      var chunkIndex = 0;
      while (offset < bytes.length) {
        final end = min(offset + chunkSize, bytes.length);
        final slice = Uint8List.sublistView(bytes, offset, end);
        final wait = bandwidthBucket.consume(slice.length);
        if (wait > Duration.zero) {
          await Future<void>.delayed(wait);
        }
        final currentIdx = chunkIndex;
        final currentOffset = offset;
        await _withRetry(
          () => apiClient.uploadChunk(
            uploadId: session.uploadId,
            chunkIndex: currentIdx,
            offset: currentOffset,
            bytes: slice,
          ),
          onAttempt: (a) => attempts = max(attempts, a),
        );
        offset = end;
        chunkIndex++;
        queue.updateProgress(taskId, transferredBytes: offset);
      }

      if (bytes.isEmpty) {
        await apiClient.uploadChunk(
          uploadId: session.uploadId,
          chunkIndex: 0,
          offset: 0,
          bytes: bytes,
        );
      }

      final commit = await _withRetry(
        () => apiClient.commitUploadSession(session.uploadId),
        onAttempt: (a) => attempts = max(attempts, a),
      );
      final verified = (commit.blake3Hex ?? expectedHash).toLowerCase();
      if (verified != expectedHash) {
        throw StateError('Upload BLAKE3 mismatch: expected $expectedHash, got $verified');
      }

      queue.markCompleted(taskId);
      final entry = TransferHistoryEntry(
        taskId: taskId,
        kind: UnifiedTransferKind.upload,
        rootId: rootId,
        path: remotePath,
        totalBytes: bytes.length,
        transferredBytes: bytes.length,
        finalStatus: TransferTaskStatus.completed,
        verifiedBlake3: verified,
        attempts: max(1, attempts),
        startedAt: startedAt,
        completedAt: DateTime.now(),
      );
      _history.add(entry);
      return entry;
    } catch (e) {
      queue.markFailed(taskId, e.toString());
      final entry = TransferHistoryEntry(
        taskId: taskId,
        kind: UnifiedTransferKind.upload,
        rootId: rootId,
        path: remotePath,
        totalBytes: bytes.length,
        transferredBytes: 0,
        finalStatus: TransferTaskStatus.failed,
        attempts: max(1, attempts),
        startedAt: startedAt,
        completedAt: DateTime.now(),
        errorMessage: e.toString(),
      );
      _history.add(entry);
      rethrow;
    }
  }

  /// Executes a resumable HTTP Range download with BLAKE3 integrity verification and throttling.
  Future<({Uint8List bytes, TransferHistoryEntry history})> executeResumableDownload({
    required String taskId,
    required String rootId,
    required String remotePath,
    required Uri downloadUri,
    required int totalBytes,
    int chunkSizeBytes = 256 * 1024,
    Uint8List? existingPrefix,
    String? expectedBlake3,
    TransferPriority priority = TransferPriority.normal,
    http.Client? httpClient,
  }) async {
    final startedAt = DateTime.now();
    final prefix = existingPrefix ?? Uint8List(0);
    queue.enqueue(
      TransferQueueItem(
        taskId: taskId,
        direction: TransferDirection.download,
        rootId: rootId,
        path: remotePath,
        totalBytes: totalBytes,
        transferredBytes: prefix.length,
        priority: priority,
        createdAt: startedAt,
      ),
    );

    final client = httpClient ?? http.Client();
    final ownsClient = httpClient == null;
    final builder = BytesBuilder(copy: false)..add(prefix);
    var offset = prefix.length;
    var attempts = 0;

    try {
      while (offset < totalBytes) {
        final endInclusive = min(offset + chunkSizeBytes - 1, totalBytes - 1);
        final currentOffset = offset;
        final chunkBytes = await _withRetry<Uint8List>(
          () async {
            final resp = await client.get(
              downloadUri,
              headers: {'Range': 'bytes=$currentOffset-$endInclusive'},
            );
            if (resp.statusCode != 206 && resp.statusCode != 200) {
              throw StateError('HTTP ${resp.statusCode} fetching range $currentOffset-$endInclusive');
            }
            return resp.bodyBytes;
          },
          onAttempt: (a) => attempts = max(attempts, a),
        );

        final wait = bandwidthBucket.consume(chunkBytes.length);
        if (wait > Duration.zero) {
          await Future<void>.delayed(wait);
        }

        builder.add(chunkBytes);
        offset += chunkBytes.length;
        queue.updateProgress(taskId, transferredBytes: offset);
      }

      final assembled = builder.takeBytes();
      final actualHash = blake3Hex(assembled).toLowerCase();
      if (expectedBlake3 != null && expectedBlake3.toLowerCase() != actualHash) {
        throw StateError(
          'Download BLAKE3 mismatch: expected ${expectedBlake3.toLowerCase()}, got $actualHash',
        );
      }

      queue.markCompleted(taskId);
      final entry = TransferHistoryEntry(
        taskId: taskId,
        kind: UnifiedTransferKind.download,
        rootId: rootId,
        path: remotePath,
        totalBytes: totalBytes,
        transferredBytes: assembled.length,
        finalStatus: TransferTaskStatus.completed,
        verifiedBlake3: actualHash,
        attempts: max(1, attempts),
        startedAt: startedAt,
        completedAt: DateTime.now(),
      );
      _history.add(entry);
      return (bytes: assembled, history: entry);
    } catch (e) {
      queue.markFailed(taskId, e.toString());
      final entry = TransferHistoryEntry(
        taskId: taskId,
        kind: UnifiedTransferKind.download,
        rootId: rootId,
        path: remotePath,
        totalBytes: totalBytes,
        transferredBytes: offset,
        finalStatus: TransferTaskStatus.failed,
        attempts: max(1, attempts),
        startedAt: startedAt,
        completedAt: DateTime.now(),
        errorMessage: e.toString(),
      );
      _history.add(entry);
      rethrow;
    } finally {
      if (ownsClient) {
        client.close();
      }
    }
  }

  Future<T> _withRetry<T>(
    Future<T> Function() action, {
    void Function(int attempt)? onAttempt,
  }) async {
    var attempt = 0;
    while (true) {
      attempt++;
      onAttempt?.call(attempt);
      try {
        return await action();
      } catch (_) {
        if (attempt >= maxRetries) rethrow;
        final delayMs = baseBackoffMs * (1 << (attempt - 1));
        await Future<void>.delayed(Duration(milliseconds: delayMs));
      }
    }
  }

  void dispose() {
    queue.dispose();
  }
}
