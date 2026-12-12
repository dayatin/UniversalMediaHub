import 'dart:async';
import 'dart:typed_data';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../api/api_client.dart';
import '../models/files.dart';
import '../sync/chunked_uploader.dart';
import '../sync/resumable_downloader.dart';
import '../sync/transfer_queue_manager.dart';
import 'providers.dart';

class FilesState {
  final String? activeRootId;
  final String currentPath;
  final List<FileNode> nodes;
  final List<TransferQueueItem> transfers;
  final List<ServerShareLink> shareLinks;
  final Map<String, Uint8List> completedDownloads;
  final bool isLoading;
  final bool isSharing;
  final String? errorMessage;

  const FilesState({
    this.activeRootId,
    this.currentPath = '/',
    this.nodes = const [],
    this.transfers = const [],
    this.shareLinks = const [],
    this.completedDownloads = const {},
    this.isLoading = false,
    this.isSharing = false,
    this.errorMessage,
  });

  FilesState copyWith({
    String? activeRootId,
    String? currentPath,
    List<FileNode>? nodes,
    List<TransferQueueItem>? transfers,
    List<ServerShareLink>? shareLinks,
    Map<String, Uint8List>? completedDownloads,
    bool? isLoading,
    bool? isSharing,
    String? errorMessage,
    bool clearError = false,
  }) {
    return FilesState(
      activeRootId: activeRootId ?? this.activeRootId,
      currentPath: currentPath ?? this.currentPath,
      nodes: nodes ?? this.nodes,
      transfers: transfers ?? this.transfers,
      shareLinks: shareLinks ?? this.shareLinks,
      completedDownloads: completedDownloads ?? this.completedDownloads,
      isLoading: isLoading ?? this.isLoading,
      isSharing: isSharing ?? this.isSharing,
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }
}

class FilesNotifier extends Notifier<FilesState> {
  ApiClient get apiClient => ref.read(apiClientProvider);

  final Map<String, ChunkedUploader> _activeUploads = {};
  final Map<String, ResumableDownloader> _activeDownloads = {};
  final Map<String, StreamSubscription<dynamic>> _transferSubs = {};
  bool _disposed = false;

  @override
  FilesState build() {
    _disposed = false;
    ref.onDispose(() {
      _disposed = true;
      for (final sub in _transferSubs.values) {
        sub.cancel();
      }
      _transferSubs.clear();
      for (final u in _activeUploads.values) {
        u.dispose();
      }
      for (final d in _activeDownloads.values) {
        d.dispose();
      }
      _activeUploads.clear();
      _activeDownloads.clear();
    });
    return const FilesState();
  }

  Future<void> selectRoot(String rootId) async {
    state = state.copyWith(activeRootId: rootId, currentPath: '/');
    await refresh();
  }

  Future<void> navigateTo(String path) async {
    state = state.copyWith(currentPath: path);
    await refresh();
  }

  Future<void> navigateUp() async {
    if (state.currentPath == '/' || state.currentPath.isEmpty) return;
    final parts = state.currentPath.split('/').where((p) => p.isNotEmpty).toList();
    if (parts.isNotEmpty) {
      parts.removeLast();
    }
    final parent = parts.isEmpty ? '/' : '/${parts.join('/')}';
    await navigateTo(parent);
  }

  Future<void> refresh() async {
    if (state.activeRootId == null) return;
    state = state.copyWith(isLoading: true, clearError: true);
    try {
      final nodes = await apiClient.browseFiles(
        state.activeRootId!,
        path: state.currentPath,
      );
      if (!_disposed) {
        state = state.copyWith(nodes: nodes, isLoading: false);
      }
    } catch (e) {
      if (!_disposed) {
        state = state.copyWith(
          isLoading: false,
          errorMessage: e.toString(),
        );
      }
    }
  }

  Future<void> createFolder(String folderName) async {
    final rootId = state.activeRootId;
    if (rootId == null || folderName.trim().isEmpty) return;
    final cleanName = folderName.trim().replaceAll('/', '_');
    final targetPath = state.currentPath == '/' ? '/$cleanName' : '${state.currentPath}/$cleanName';
    await apiClient.createDirectory(rootId, targetPath);
    await refresh();
  }

  Future<void> deleteFile(String path) async {
    final rootId = state.activeRootId;
    if (rootId == null) return;
    await apiClient.deleteEntry(rootId, path);
    await refresh();
  }

  Future<UploadCommitResponse?> uploadBytes({
    required String fileName,
    required Uint8List bytes,
    String? rootIdOverride,
    String? targetPathOverride,
    int? chunkSizeBytes,
  }) async {
    final rootId = rootIdOverride ?? state.activeRootId;
    if (rootId == null) return null;
    final cleanName = fileName.trim().isEmpty ? 'upload.bin' : fileName.trim();
    final targetPath = targetPathOverride ??
        (state.currentPath == '/' ? '/$cleanName' : '${state.currentPath}/$cleanName');

    final taskId = 'up_${DateTime.now().microsecondsSinceEpoch}';
    final uploader = ChunkedUploader(
      apiClient: apiClient,
      rootId: rootId,
      targetPath: targetPath,
      fileBytes: bytes,
      preferredChunkSize: chunkSizeBytes,
    );
    _activeUploads[taskId] = uploader;

    _upsertTransfer(
      TransferQueueItem(
        taskId: taskId,
        direction: TransferDirection.upload,
        rootId: rootId,
        path: targetPath,
        totalBytes: bytes.length,
        status: TransferTaskStatus.running,
        createdAt: DateTime.now(),
      ),
    );

    _transferSubs[taskId] = uploader.progressStream.listen((prog) {
      _upsertTransfer(
        TransferQueueItem(
          taskId: taskId,
          direction: TransferDirection.upload,
          rootId: rootId,
          path: targetPath,
          totalBytes: prog.totalBytes,
          transferredBytes: prog.bytesUploaded,
          status: _mapUploadStatus(prog.status),
          speedBytesPerSec: prog.speedBytesPerSec,
          createdAt: DateTime.now(),
          errorMessage: prog.errorMessage,
        ),
      );
    });

    try {
      final result = await uploader.start();
      if (!uploader.isPaused && !uploader.isAborted) {
        await refresh();
      }
      return result;
    } catch (_) {
      return null;
    }
  }

  Future<Uint8List?> downloadFile({
    required FileNode node,
    int chunkSizeBytes = 524288,
  }) async {
    final taskId = 'dl_${DateTime.now().microsecondsSinceEpoch}';
    final downloader = ResumableDownloader(
      apiClient: apiClient,
      taskId: taskId,
      rootId: node.rootId.isNotEmpty ? node.rootId : (state.activeRootId ?? ''),
      path: node.path,
      expectedTotalBytes: node.sizeBytes,
      chunkSizeBytes: chunkSizeBytes,
    );
    _activeDownloads[taskId] = downloader;

    _upsertTransfer(
      TransferQueueItem(
        taskId: taskId,
        direction: TransferDirection.download,
        rootId: downloader.rootId,
        path: node.path,
        totalBytes: node.sizeBytes,
        status: TransferTaskStatus.running,
        createdAt: DateTime.now(),
      ),
    );

    _transferSubs[taskId] = downloader.progressStream.listen((prog) {
      _upsertTransfer(
        TransferQueueItem(
          taskId: taskId,
          direction: TransferDirection.download,
          rootId: downloader.rootId,
          path: node.path,
          totalBytes: prog.totalBytes,
          transferredBytes: prog.bytesDownloaded,
          status: _mapDownloadStatus(prog.status),
          speedBytesPerSec: prog.speedBytesPerSec,
          createdAt: DateTime.now(),
          errorMessage: prog.errorMessage,
        ),
      );
    });

    try {
      final bytes = await downloader.start();
      if (!_disposed && downloader.currentProgress.status == ResumableDownloadStatus.completed) {
        state = state.copyWith(
          completedDownloads: {
            ...state.completedDownloads,
            taskId: bytes,
          },
        );
      }
      return bytes;
    } catch (_) {
      return null;
    }
  }

  Future<void> pauseTransfer(String taskId) async {
    _activeUploads[taskId]?.pause();
    _activeDownloads[taskId]?.pause();
  }

  Future<void> resumeTransfer(String taskId) async {
    final uploader = _activeUploads[taskId];
    if (uploader != null) {
      await uploader.resume();
      return;
    }
    final downloader = _activeDownloads[taskId];
    if (downloader != null) {
      final bytes = await downloader.resume();
      if (!_disposed && downloader.currentProgress.status == ResumableDownloadStatus.completed) {
        state = state.copyWith(
          completedDownloads: {
            ...state.completedDownloads,
            taskId: bytes,
          },
        );
      }
    }
  }

  Future<void> cancelTransfer(String taskId) async {
    final uploader = _activeUploads[taskId];
    if (uploader != null) {
      await uploader.cancel();
    }
    _activeDownloads[taskId]?.cancel();
  }

  void clearCompletedTransfers() {
    state = state.copyWith(
      transfers: state.transfers.where((t) => !t.isDone).toList(),
    );
  }

  Future<void> loadShareLinks({String? path}) async {
    state = state.copyWith(isSharing: true, clearError: true);
    try {
      final links = await apiClient.listServerShareLinks(
        rootId: state.activeRootId,
        path: path,
      );
      if (!_disposed) {
        state = state.copyWith(shareLinks: links, isSharing: false);
      }
    } catch (e) {
      if (!_disposed) {
        state = state.copyWith(isSharing: false, errorMessage: e.toString());
      }
    }
  }

  Future<ServerShareLink?> createExpiringShareLink({
    required String path,
    String? rootIdOverride,
    String? password,
    int? expiresInHours = 168,
    int? maxDownloads,
    String? label,
  }) async {
    final rootId = rootIdOverride ?? state.activeRootId;
    if (rootId == null || rootId.isEmpty) return null;
    state = state.copyWith(isSharing: true, clearError: true);
    try {
      final created = await apiClient.createServerShareLink(
        rootId: rootId,
        path: path,
        password: password,
        expiresInHours: expiresInHours,
        maxDownloads: maxDownloads,
        label: label,
      );
      if (!_disposed) {
        state = state.copyWith(
          shareLinks: [created, ...state.shareLinks.where((l) => l.shareId != created.shareId)],
          isSharing: false,
        );
      }
      return created;
    } catch (e) {
      if (!_disposed) {
        state = state.copyWith(isSharing: false, errorMessage: e.toString());
      }
      return null;
    }
  }

  Future<bool> revokeShareLink(String shareId) async {
    try {
      await apiClient.revokeServerShareLink(shareId);
      await loadShareLinks();
      return true;
    } catch (e) {
      if (!_disposed) {
        state = state.copyWith(errorMessage: e.toString());
      }
      return false;
    }
  }

  void _upsertTransfer(TransferQueueItem item) {
    if (_disposed) return;
    final next = List<TransferQueueItem>.from(state.transfers);
    final idx = next.indexWhere((t) => t.taskId == item.taskId);
    if (idx >= 0) {
      next[idx] = item;
    } else {
      next.insert(0, item);
    }
    state = state.copyWith(transfers: next);
  }

  TransferTaskStatus _mapUploadStatus(ChunkedUploadStatus status) {
    switch (status) {
      case ChunkedUploadStatus.idle:
      case ChunkedUploadStatus.initializing:
        return TransferTaskStatus.pending;
      case ChunkedUploadStatus.uploading:
        return TransferTaskStatus.running;
      case ChunkedUploadStatus.paused:
        return TransferTaskStatus.paused;
      case ChunkedUploadStatus.committed:
        return TransferTaskStatus.completed;
      case ChunkedUploadStatus.aborted:
        return TransferTaskStatus.cancelled;
      case ChunkedUploadStatus.error:
        return TransferTaskStatus.failed;
    }
  }

  TransferTaskStatus _mapDownloadStatus(ResumableDownloadStatus status) {
    switch (status) {
      case ResumableDownloadStatus.idle:
        return TransferTaskStatus.pending;
      case ResumableDownloadStatus.downloading:
        return TransferTaskStatus.running;
      case ResumableDownloadStatus.paused:
        return TransferTaskStatus.paused;
      case ResumableDownloadStatus.completed:
        return TransferTaskStatus.completed;
      case ResumableDownloadStatus.cancelled:
        return TransferTaskStatus.cancelled;
      case ResumableDownloadStatus.error:
        return TransferTaskStatus.failed;
    }
  }
}
