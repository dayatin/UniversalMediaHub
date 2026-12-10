import 'dart:async';
import 'dart:io';
import 'dart:typed_data';
import 'package:http/http.dart' as http;
import 'package:path/path.dart' as p;
import '../cache/cache_repository.dart';
import 'download_item.dart';
import 'encrypted_container.dart';

class OfflineDownloadManager {
  static const int defaultStorageCapBytes = 4 * 1024 * 1024 * 1024; // 4 GiB default cap
  static const int defaultChunkSizeBytes = 262144; // 256 KiB HTTP Range chunks

  final http.Client _httpClient;
  final OfflineCacheRepository cacheRepository;
  final String? storageDirectoryPath;
  int maxStorageBytes;

  final Map<String, OfflineDownloadItem> _items = {};
  final Map<String, Uint8List> _containerStore = {};
  final Map<String, BytesBuilder> _partialBuffer = {};
  final Set<String> _pausedOrCancelledIds = {};
  bool _disposed = false;

  final StreamController<List<OfflineDownloadItem>> _streamController =
      StreamController<List<OfflineDownloadItem>>.broadcast();

  OfflineDownloadManager({
    http.Client? httpClient,
    required this.cacheRepository,
    this.storageDirectoryPath,
    this.maxStorageBytes = defaultStorageCapBytes,
  }) : _httpClient = httpClient ?? http.Client();

  List<OfflineDownloadItem> get items => _items.values.toList();
  Stream<List<OfflineDownloadItem>> get downloadsStream => _streamController.stream;

  int get usedStorageBytes {
    var total = 0;
    for (final item in _items.values) {
      if (item.status == DownloadStatus.completed) {
        total += item.totalBytes > 0 ? item.totalBytes : item.bytesDownloaded;
      } else if (item.status != DownloadStatus.failed) {
        total += item.bytesDownloaded;
      }
    }
    return total;
  }

  int get remainingStorageBytes => (maxStorageBytes - usedStorageBytes).clamp(0, maxStorageBytes);

  void setStorageCapBytes(int bytes) {
    maxStorageBytes = bytes < 0 ? 0 : bytes;
    _emitUpdate();
  }

  Future<void> initialize() async {
    final persisted = await cacheRepository.getAllDownloadItems();
    for (final item in persisted) {
      // Interrupted in-flight downloads recover cleanly as paused so users can resume from byte offset.
      final recovered = item.status == DownloadStatus.downloading
          ? item.copyWith(status: DownloadStatus.paused)
          : item;
      _items[recovered.mediaId] = recovered;
    }
    _emitUpdate();
  }

  bool hasCompletedDownload(String mediaId) {
    final item = _items[mediaId];
    return item != null && item.status == DownloadStatus.completed;
  }

  Future<void> enqueueDownload({
    required String mediaId,
    required String title,
    required String downloadUrl,
    required int totalBytes,
    String mediaType = 'movie',
    String fileExtension = 'mp4',
    bool encryptOnDevice = true,
    int chunkSizeBytes = defaultChunkSizeBytes,
    Map<String, String> httpHeaders = const {},
  }) async {
    final key = EncryptedMediaContainer.generateKey();
    final keyHex = EncryptedMediaContainer.keyToHex(key);

    final basePath = storageDirectoryPath ?? '/offline';
    final extSuffix = encryptOnDevice ? 'umh' : fileExtension;
    final targetPath = p.join(basePath, '$mediaId.$extSuffix');

    final item = OfflineDownloadItem(
      mediaId: mediaId,
      title: title,
      downloadUrl: downloadUrl,
      mediaType: mediaType,
      fileExtension: fileExtension,
      totalBytes: totalBytes,
      bytesDownloaded: 0,
      status: DownloadStatus.downloading,
      targetFilePath: targetPath,
      encryptionKeyHex: keyHex,
      encryptOnDevice: encryptOnDevice,
      chunkSizeBytes: chunkSizeBytes > 0 ? chunkSizeBytes : defaultChunkSizeBytes,
      createdAt: DateTime.now(),
    );

    if (totalBytes > 0 && usedStorageBytes + totalBytes > maxStorageBytes) {
      final capErr = item.copyWith(
        status: DownloadStatus.failed,
        errorMessage: 'Offline storage cap exceeded ($maxStorageBytes bytes max)',
      );
      _items[mediaId] = capErr;
      await cacheRepository.saveDownloadItem(capErr);
      _emitUpdate();
      return;
    }

    _pausedOrCancelledIds.remove(mediaId);
    _partialBuffer[mediaId] = BytesBuilder(copy: false);
    _items[mediaId] = item;
    await cacheRepository.saveDownloadItem(item);
    _emitUpdate();

    await _runChunkedDownloadLoop(item, httpHeaders: httpHeaders);
  }

  Future<void> pauseDownload(String mediaId) async {
    _pausedOrCancelledIds.add(mediaId);
    final existing = _items[mediaId];
    if (existing != null && existing.status == DownloadStatus.downloading) {
      final paused = existing.copyWith(status: DownloadStatus.paused);
      _items[mediaId] = paused;
      await cacheRepository.saveDownloadItem(paused);
      _emitUpdate();
    }
  }

  Future<void> resumeDownload(
    String mediaId, {
    Map<String, String> httpHeaders = const {},
  }) async {
    final existing = _items[mediaId];
    if (existing == null || existing.downloadUrl == null || existing.status == DownloadStatus.completed) {
      return;
    }
    if (existing.totalBytes > 0 &&
        (existing.totalBytes - existing.bytesDownloaded) > remainingStorageBytes) {
      final failed = existing.copyWith(
        status: DownloadStatus.failed,
        errorMessage: 'Offline storage cap exceeded ($maxStorageBytes bytes max)',
      );
      _items[mediaId] = failed;
      await cacheRepository.saveDownloadItem(failed);
      _emitUpdate();
      return;
    }

    _pausedOrCancelledIds.remove(mediaId);
    final resuming = existing.copyWith(
      status: DownloadStatus.downloading,
      clearError: true,
    );
    _items[mediaId] = resuming;
    await cacheRepository.saveDownloadItem(resuming);
    _emitUpdate();

    await _runChunkedDownloadLoop(resuming, httpHeaders: httpHeaders);
  }

  Future<void> _runChunkedDownloadLoop(
    OfflineDownloadItem initialItem, {
    Map<String, String> httpHeaders = const {},
  }) async {
    var current = initialItem;
    final mediaId = current.mediaId;
    final url = current.downloadUrl;
    if (url == null || url.isEmpty) return;

    final partial = _partialBuffer.putIfAbsent(mediaId, () => BytesBuilder(copy: false));
    if (storageDirectoryPath != null && partial.length == 0) {
      final partFile = File('${current.targetFilePath}.part');
      if (await partFile.exists()) {
        final existingBytes = await partFile.readAsBytes();
        partial.add(existingBytes);
        current = current.copyWith(bytesDownloaded: existingBytes.length);
      }
    }

    try {
      var offset = current.bytesDownloaded;
      final expectedTotal = current.totalBytes;

      while (!_pausedOrCancelledIds.contains(mediaId) && !_disposed) {
        final chunkSize = current.chunkSizeBytes;
        final endInclusive = expectedTotal > 0
            ? ((offset + chunkSize - 1).clamp(offset, expectedTotal - 1))
            : (offset + chunkSize - 1);

        final headers = <String, String>{
          ...httpHeaders,
          'Range': 'bytes=$offset-$endInclusive',
        };

        final response = await _httpClient.get(Uri.parse(url), headers: headers);
        if (_pausedOrCancelledIds.contains(mediaId) || _disposed) {
          break;
        }

        if (response.statusCode == 200) {
          // Server sent entire payload cleanly without byte-range slicing.
          final allBytes = response.bodyBytes;
          final builder = BytesBuilder(copy: false)..add(allBytes);
          _partialBuffer[mediaId] = builder;
          offset = allBytes.length;
          current = current.copyWith(
            totalBytes: allBytes.length,
            bytesDownloaded: offset,
          );
          await _finalizeCompletedDownload(current, allBytes);
          return;
        } else if (response.statusCode == 206) {
          final chunk = response.bodyBytes;
          if (chunk.isEmpty) {
            break;
          }
          partial.add(chunk);
          offset += chunk.length;

          if (storageDirectoryPath != null) {
            final partFile = File('${current.targetFilePath}.part');
            if (!await partFile.parent.exists()) {
              await partFile.parent.create(recursive: true);
            }
            await partFile.writeAsBytes(chunk, mode: FileMode.append);
          }

          current = current.copyWith(bytesDownloaded: offset);
          _items[mediaId] = current;
          await cacheRepository.saveDownloadItem(current);
          _emitUpdate();

          final reachedEnd =
              (expectedTotal > 0 && offset >= expectedTotal) ||
              (expectedTotal <= 0 && chunk.length < chunkSize);
          if (reachedEnd) {
            final plainBytes = _partialBuffer.remove(mediaId)?.toBytes() ?? Uint8List(0);
            await _finalizeCompletedDownload(
              current.copyWith(totalBytes: plainBytes.length, bytesDownloaded: plainBytes.length),
              plainBytes,
            );
            return;
          }
        } else if (response.statusCode == 416 && offset > 0) {
          final plainBytes = _partialBuffer.remove(mediaId)?.toBytes() ?? Uint8List(0);
          await _finalizeCompletedDownload(
            current.copyWith(totalBytes: plainBytes.length, bytesDownloaded: plainBytes.length),
            plainBytes,
          );
          return;
        } else {
          final failedItem = current.copyWith(
            status: DownloadStatus.failed,
            errorMessage: 'Server responded with status ${response.statusCode}',
          );
          _items[mediaId] = failedItem;
          await cacheRepository.saveDownloadItem(failedItem);
          _emitUpdate();
          return;
        }
      }

      if (_pausedOrCancelledIds.contains(mediaId) && _items.containsKey(mediaId)) {
        final paused = current.copyWith(status: DownloadStatus.paused);
        _items[mediaId] = paused;
        await cacheRepository.saveDownloadItem(paused);
        _emitUpdate();
      }
    } catch (e) {
      if (_pausedOrCancelledIds.contains(mediaId)) {
        final paused = current.copyWith(status: DownloadStatus.paused);
        _items[mediaId] = paused;
        await cacheRepository.saveDownloadItem(paused);
        _emitUpdate();
        return;
      }
      final failedItem = current.copyWith(
        status: DownloadStatus.failed,
        errorMessage: e.toString(),
      );
      _items[mediaId] = failedItem;
      await cacheRepository.saveDownloadItem(failedItem);
      _emitUpdate();
    }
  }

  Future<void> _finalizeCompletedDownload(OfflineDownloadItem item, Uint8List plainBytes) async {
    final mediaId = item.mediaId;
    final Uint8List storedPayload;
    if (item.encryptOnDevice) {
      final key = EncryptedMediaContainer.hexToKey(item.encryptionKeyHex);
      storedPayload = EncryptedMediaContainer.pack(plainBytes, key);
    } else {
      storedPayload = plainBytes;
    }

    _containerStore[mediaId] = storedPayload;
    _partialBuffer.remove(mediaId);

    if (storageDirectoryPath != null) {
      final finalFile = File(item.targetFilePath);
      if (!await finalFile.parent.exists()) {
        await finalFile.parent.create(recursive: true);
      }
      await finalFile.writeAsBytes(storedPayload, flush: true);
      final partFile = File('${item.targetFilePath}.part');
      if (await partFile.exists()) {
        await partFile.delete();
      }
    }

    final completedItem = item.copyWith(
      totalBytes: plainBytes.length,
      bytesDownloaded: plainBytes.length,
      status: DownloadStatus.completed,
      clearError: true,
    );
    _items[mediaId] = completedItem;
    await cacheRepository.saveDownloadItem(completedItem);
    _emitUpdate();
  }

  Uint8List? getDecryptedPayload(String mediaId) {
    final item = _items[mediaId];
    if (item == null || item.status != DownloadStatus.completed) {
      return null;
    }

    Uint8List? raw = _containerStore[mediaId];
    if (raw == null && storageDirectoryPath != null) {
      final f = File(item.targetFilePath);
      if (f.existsSync()) {
        raw = f.readAsBytesSync();
        _containerStore[mediaId] = raw;
      }
    }
    if (raw == null) return null;

    if (!item.encryptOnDevice) return raw;
    final key = EncryptedMediaContainer.hexToKey(item.encryptionKeyHex);
    return EncryptedMediaContainer.unpack(raw, key);
  }

  /// Materializes an offline playable `file://` URI for native playback in airplane mode.
  Future<String?> materializePlayableFilePath(String mediaId) async {
    final item = _items[mediaId];
    if (item == null || item.status != DownloadStatus.completed) {
      return null;
    }

    if (!item.encryptOnDevice && storageDirectoryPath != null && await File(item.targetFilePath).exists()) {
      return Uri.file(item.targetFilePath).toString();
    }

    final plain = getDecryptedPayload(mediaId);
    if (plain == null) return null;

    final dirPath = storageDirectoryPath ?? Directory.systemTemp.path;
    final outFile = File(p.join(dirPath, 'umh_play_$mediaId.${item.fileExtension}'));
    if (!await outFile.parent.exists()) {
      await outFile.parent.create(recursive: true);
    }
    await outFile.writeAsBytes(plain, flush: true);
    return Uri.file(outFile.path).toString();
  }

  Future<void> removeDownload(String mediaId) async {
    _pausedOrCancelledIds.add(mediaId);
    final removed = _items.remove(mediaId);
    _containerStore.remove(mediaId);
    _partialBuffer.remove(mediaId);

    if (removed != null && storageDirectoryPath != null) {
      for (final path in [
        removed.targetFilePath,
        '${removed.targetFilePath}.part',
        p.join(storageDirectoryPath!, 'umh_play_$mediaId.${removed.fileExtension}'),
      ]) {
        final f = File(path);
        if (await f.exists()) {
          await f.delete();
        }
      }
    }

    await cacheRepository.deleteDownloadItem(mediaId);
    _emitUpdate();
  }

  void _emitUpdate() {
    if (!_disposed && !_streamController.isClosed) {
      _streamController.add(items);
    }
  }

  void dispose() {
    _disposed = true;
    _streamController.close();
  }
}
