import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';
import 'package:http/http.dart' as http;
import '../cache/cache_repository.dart';
import 'download_item.dart';
import 'encrypted_container.dart';

class OfflineDownloadManager {
  final http.Client _httpClient;
  final OfflineCacheRepository cacheRepository;

  final Map<String, OfflineDownloadItem> _items = {};
  final Map<String, Uint8List> _encryptedStore = {};
  final StreamController<List<OfflineDownloadItem>> _streamController =
      StreamController<List<OfflineDownloadItem>>.broadcast();

  OfflineDownloadManager({
    http.Client? httpClient,
    required this.cacheRepository,
  }) : _httpClient = httpClient ?? http.Client();

  List<OfflineDownloadItem> get items => _items.values.toList();
  Stream<List<OfflineDownloadItem>> get downloadsStream => _streamController.stream;

  Future<void> enqueueDownload({
    required String mediaId,
    required String title,
    required String downloadUrl,
    required int totalBytes,
  }) async {
    final key = EncryptedMediaContainer.generateKey();
    final keyHex = EncryptedMediaContainer.keyToHex(key);

    final item = OfflineDownloadItem(
      mediaId: mediaId,
      title: title,
      totalBytes: totalBytes,
      status: DownloadStatus.downloading,
      targetFilePath: '/offline/$mediaId.umh',
      encryptionKeyHex: keyHex,
      createdAt: DateTime.now(),
    );

    _items[mediaId] = item;
    await cacheRepository.setString('download_$mediaId', jsonEncode(item.toJson()));
    _emitUpdate();

    try {
      final response = await _httpClient.get(Uri.parse(downloadUrl));
      if (response.statusCode >= 200 && response.statusCode < 300) {
        final plainBytes = response.bodyBytes;
        // Pack into encrypted container
        final encrypted = EncryptedMediaContainer.pack(plainBytes, key);
        _encryptedStore[mediaId] = encrypted;

        final completedItem = item.copyWith(
          bytesDownloaded: plainBytes.length,
          status: DownloadStatus.completed,
        );
        _items[mediaId] = completedItem;
        await cacheRepository.setString('download_$mediaId', jsonEncode(completedItem.toJson()));
        _emitUpdate();
      } else {
        final failedItem = item.copyWith(
          status: DownloadStatus.failed,
          errorMessage: 'Server responded with status ${response.statusCode}',
        );
        _items[mediaId] = failedItem;
        await cacheRepository.setString('download_$mediaId', jsonEncode(failedItem.toJson()));
        _emitUpdate();
      }
    } catch (e) {
      final failedItem = item.copyWith(
        status: DownloadStatus.failed,
        errorMessage: e.toString(),
      );
      _items[mediaId] = failedItem;
      await cacheRepository.setString('download_$mediaId', jsonEncode(failedItem.toJson()));
      _emitUpdate();
    }
  }

  Uint8List? getDecryptedPayload(String mediaId) {
    final item = _items[mediaId];
    final encrypted = _encryptedStore[mediaId];
    if (item == null || encrypted == null || item.status != DownloadStatus.completed) {
      return null;
    }

    final key = EncryptedMediaContainer.hexToKey(item.encryptionKeyHex);
    return EncryptedMediaContainer.unpack(encrypted, key);
  }

  Future<void> removeDownload(String mediaId) async {
    _items.remove(mediaId);
    _encryptedStore.remove(mediaId);
    await cacheRepository.remove('download_$mediaId');
    _emitUpdate();
  }

  void _emitUpdate() {
    _streamController.add(items);
  }

  void dispose() {
    _streamController.close();
  }
}
