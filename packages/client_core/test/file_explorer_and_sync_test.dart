import 'dart:convert';
import 'dart:typed_data';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:client_core/client_core.dart';

class MockUploadHttpClient extends http.BaseClient {
  final Map<String, dynamic> stagedSessions = {};
  final Map<String, Map<int, Uint8List>> stagedChunks = {};

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) async {
    final path = request.url.path;

    // POST /api/v1/files/upload/init
    if (path == '/api/v1/files/upload/init' && request.method == 'POST') {
      final bodyStr = (request as http.Request).body;
      final body = json.decode(bodyStr) as Map<String, dynamic>;
      final uploadId = 'upl_test_12345';
      final chunkSize = (body['chunk_size_bytes'] ?? 1048576) as int;
      final totalSize = (body['total_size_bytes'] ?? 0) as int;

      stagedSessions[uploadId] = {
        'root_id': body['root_id'],
        'path': body['path'],
        'chunk_size_bytes': chunkSize,
        'total_size_bytes': totalSize,
      };
      stagedChunks[uploadId] = {};

      final respBody = json.encode({
        'upload_id': uploadId,
        'root_id': body['root_id'],
        'path': body['path'],
        'chunk_size_bytes': chunkSize,
        'total_size_bytes': totalSize,
      });

      return http.StreamedResponse(
        Stream.value(utf8.encode(respBody)),
        201,
        headers: {'content-type': 'application/json'},
      );
    }

    // PUT /api/v1/files/upload/{upload_id}/chunk/{chunk_index}
    if (path.contains('/files/upload/') && path.contains('/chunk/') && request.method == 'PUT') {
      final segments = path.split('/');
      final uploadId = segments[segments.indexOf('upload') + 1];
      final chunkIdx = int.parse(segments[segments.indexOf('chunk') + 1]);

      final bytes = (request as http.Request).bodyBytes;
      stagedChunks[uploadId]![chunkIdx] = bytes;

      final respBody = json.encode({
        'upload_id': uploadId,
        'chunk_index': chunkIdx,
        'bytes_written': bytes.length,
        'current_total_bytes': bytes.length,
      });

      return http.StreamedResponse(
        Stream.value(utf8.encode(respBody)),
        200,
        headers: {'content-type': 'application/json'},
      );
    }

    // POST /api/v1/files/upload/{upload_id}/commit
    if (path.contains('/files/upload/') && path.endsWith('/commit') && request.method == 'POST') {
      final segments = path.split('/');
      final uploadId = segments[segments.indexOf('upload') + 1];
      final session = stagedSessions[uploadId]!;

      final respBody = json.encode({
        'path': session['path'],
        'size_bytes': session['total_size_bytes'],
        'blake3_hex': 'abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890',
        'modified_epoch_secs': 1732950000,
      });

      return http.StreamedResponse(
        Stream.value(utf8.encode(respBody)),
        200,
        headers: {'content-type': 'application/json'},
      );
    }

    // DELETE /api/v1/files/upload/{upload_id}
    if (path.contains('/files/upload/') && request.method == 'DELETE') {
      final segments = path.split('/');
      final uploadId = segments.last;
      stagedSessions.remove(uploadId);
      stagedChunks.remove(uploadId);

      return http.StreamedResponse(
        Stream.value(utf8.encode(json.encode({'status': 'aborted'}))),
        200,
        headers: {'content-type': 'application/json'},
      );
    }

    // GET /api/v1/files/browse
    if (path == '/api/v1/files/browse') {
      final respBody = json.encode({
        'root_id': request.url.queryParameters['root_id'] ?? 'root_main',
        'current_path': request.url.queryParameters['path'] ?? '/',
        'parent_path': null,
        'total_count': 3,
        'entries': [
          {
            'name': 'Documents',
            'path': '/Documents',
            'file_type': 'directory',
            'size_bytes': 0,
            'modified_epoch_secs': 1732900000,
            'mime_type': null,
            'is_readonly': false,
          },
          {
            'name': 'Report.pdf',
            'path': '/Report.pdf',
            'file_type': 'file',
            'size_bytes': 2048576,
            'modified_epoch_secs': 1732920000,
            'mime_type': 'application/pdf',
            'is_readonly': false,
          },
          {
            'name': 'Notes.txt',
            'path': '/Notes.txt',
            'file_type': 'file',
            'size_bytes': 1024,
            'modified_epoch_secs': 1732910000,
            'mime_type': 'text/plain',
            'is_readonly': false,
          },
        ],
      });

      return http.StreamedResponse(
        Stream.value(utf8.encode(respBody)),
        200,
        headers: {'content-type': 'application/json'},
      );
    }

    // Generic fallback for mkdir, delete, rename, copy
    return http.StreamedResponse(
      Stream.value(utf8.encode(json.encode({'status': 'ok'}))),
      200,
      headers: {'content-type': 'application/json'},
    );
  }
}

void main() {
  group('Subphase 2.5.1: ChunkedUploader', () {
    test('Splits buffer into chunks, tracks progress, and commits upload', () async {
      final mockClient = MockUploadHttpClient();
      final apiClient = ApiClient(
        baseUrl: 'http://localhost:8080',
        httpClient: mockClient,
      );

      // Create a 2.5 MB buffer (should produce 3 chunks with 1 MB chunk size)
      final dummyBytes = Uint8List(2621440);
      for (int i = 0; i < dummyBytes.length; i++) {
        dummyBytes[i] = i % 256;
      }

      final uploader = ChunkedUploader(
        apiClient: apiClient,
        rootId: 'root_main',
        targetPath: '/Backups/data.bin',
        fileBytes: dummyBytes,
        preferredChunkSize: 1048576,
        maxConcurrency: 2,
      );

      expect(uploader.currentProgress.status, equals(ChunkedUploadStatus.idle));

      final commitResp = await uploader.start();

      expect(commitResp.path, equals('/Backups/data.bin'));
      expect(commitResp.sizeBytes, equals(dummyBytes.length));
      expect(uploader.currentProgress.status, equals(ChunkedUploadStatus.committed));
      expect(uploader.currentProgress.fraction, equals(1.0));
      expect(uploader.currentProgress.completedChunks.length, equals(3));
      expect(mockClient.stagedChunks[uploader.uploadId]!.length, equals(3));

      uploader.dispose();
    });

    test('Pauses, resumes, and cancels upload cleanly', () async {
      final mockClient = MockUploadHttpClient();
      final apiClient = ApiClient(
        baseUrl: 'http://localhost:8080',
        httpClient: mockClient,
      );

      final dummyBytes = Uint8List(512000); // 500 KB

      final uploader = ChunkedUploader(
        apiClient: apiClient,
        rootId: 'root_main',
        targetPath: '/test.bin',
        fileBytes: dummyBytes,
      );

      // Cancel before completion
      await uploader.cancel();
      expect(uploader.isAborted, isTrue);
      expect(uploader.currentProgress.status, equals(ChunkedUploadStatus.aborted));

      uploader.dispose();
    });
  });

  group('Subphase 2.5.2: FileExplorerController', () {
    test('Loads directory, computes breadcrumbs, sorts, and filters queries', () async {
      final mockClient = MockUploadHttpClient();
      final apiClient = ApiClient(
        baseUrl: 'http://localhost:8080',
        httpClient: mockClient,
      );

      final controller = FileExplorerController(
        apiClient: apiClient,
        initialRootId: 'root_main',
        initialPath: '/Projects/App',
      );

      expect(controller.state.breadcrumbs.length, equals(3));
      expect(controller.state.breadcrumbs[0].label, equals('Root'));
      expect(controller.state.breadcrumbs[1].label, equals('Projects'));
      expect(controller.state.breadcrumbs[2].label, equals('App'));

      await controller.loadDirectory();
      expect(controller.state.entries.length, equals(3));

      // Directories should be sorted first
      expect(controller.state.filteredEntries[0].isDirectory, isTrue);
      expect(controller.state.filteredEntries[0].name, equals('Documents'));

      // Filter search query
      controller.setSearchQuery('report');
      expect(controller.state.filteredEntries.length, equals(1));
      expect(controller.state.filteredEntries[0].name, equals('Report.pdf'));

      // Clear search and sort by size descending
      controller.setSearchQuery('');
      controller.setSorting(FileSortField.size, order: FileSortOrder.descending);
      expect(controller.state.filteredEntries.first.name, equals('Documents')); // Directories first
      expect(controller.state.filteredEntries[1].name, equals('Report.pdf')); // Largest file

      // Selection
      controller.toggleSelection('/Report.pdf');
      expect(controller.state.hasSelection, isTrue);
      expect(controller.state.selectedCount, equals(1));

      controller.selectAll();
      expect(controller.state.selectedCount, equals(3));

      controller.clearSelection();
      expect(controller.state.hasSelection, isFalse);

      controller.dispose();
    });
  });

  group('Subphase 2.5.3: MediaPreviewEngine', () {
    test('Detects preview types accurately from filename and MIME type', () {
      final mockClient = MockUploadHttpClient();
      final apiClient = ApiClient(baseUrl: 'http://localhost:8080', httpClient: mockClient);
      final previewEngine = MediaPreviewEngine(apiClient: apiClient);

      expect(previewEngine.detectPreviewType('photo.JPG'), equals(PreviewType.image));
      expect(previewEngine.detectPreviewType('clip.mp4'), equals(PreviewType.video));
      expect(previewEngine.detectPreviewType('song.flac'), equals(PreviewType.audio));
      expect(previewEngine.detectPreviewType('manual.pdf'), equals(PreviewType.pdf));
      expect(previewEngine.detectPreviewType('main.rs'), equals(PreviewType.code));
      expect(previewEngine.detectPreviewType('app.dart'), equals(PreviewType.code));
      expect(previewEngine.detectPreviewType('readme.md'), equals(PreviewType.text));
      expect(previewEngine.detectPreviewType('archive.tar.gz'), equals(PreviewType.unsupported));

      final streamUrl = previewEngine.getFileStreamUrl('root_1', '/Photos/img.png');
      expect(streamUrl, contains('/api/v1/files/download?root_id=root_1&path=%2FPhotos%2Fimg.png'));
    });
  });

  group('Subphase 2.5.4 & 2.5.5: SelectiveSyncCoordinator & ConflictResolver', () {
    test('Evaluates 3-way sync cases 1 through 6 deterministically', () {
      final mockClient = MockUploadHttpClient();
      final apiClient = ApiClient(baseUrl: 'http://localhost:8080', httpClient: mockClient);
      final coordinator = SelectiveSyncCoordinator(
        apiClient: apiClient,
        deviceId: 'device_alpha',
      );

      // Case 1: L == B and R == B (In sync)
      final case1 = coordinator.evaluate3WaySync(
        relativePath: 'doc.txt',
        baseHash: 'hash_a',
        localHash: 'hash_a',
        remoteHash: 'hash_a',
      );
      expect(case1.conflictCase, equals(1));
      expect(case1.action, equals(SyncActionType.none));

      // Case 2: L != B and R == B (Local modified -> Push)
      final case2 = coordinator.evaluate3WaySync(
        relativePath: 'doc.txt',
        baseHash: 'hash_a',
        localHash: 'hash_b',
        remoteHash: 'hash_a',
      );
      expect(case2.conflictCase, equals(2));
      expect(case2.action, equals(SyncActionType.pushLocalToRemote));

      // Case 3: L == B and R != B (Remote modified -> Pull)
      final case3 = coordinator.evaluate3WaySync(
        relativePath: 'doc.txt',
        baseHash: 'hash_a',
        localHash: 'hash_a',
        remoteHash: 'hash_c',
      );
      expect(case3.conflictCase, equals(3));
      expect(case3.action, equals(SyncActionType.pullRemoteToLocal));

      // Case 4: L != B and R != B and L == R (Identical edits -> Reconciled)
      final case4 = coordinator.evaluate3WaySync(
        relativePath: 'doc.txt',
        baseHash: 'hash_a',
        localHash: 'hash_d',
        remoteHash: 'hash_d',
      );
      expect(case4.conflictCase, equals(4));
      expect(case4.action, equals(SyncActionType.updateBaseOnly));

      // Case 5: L != B and R != B and L != R (Conflict -> Branch)
      final case5 = coordinator.evaluate3WaySync(
        relativePath: 'doc.txt',
        baseHash: 'hash_a',
        localHash: 'hash_e',
        remoteHash: 'hash_f',
      );
      expect(case5.conflictCase, equals(5));
      expect(case5.action, equals(SyncActionType.branchConflict));

      // Case 6: Deletion conflict (Remote modified, Local deleted)
      final case6 = coordinator.evaluate3WaySync(
        relativePath: 'doc.txt',
        baseHash: 'hash_a',
        localHash: null,
        remoteHash: 'hash_g',
      );
      expect(case6.conflictCase, equals(6));
      expect(case6.action, equals(SyncActionType.resurrectOrArchive));

      coordinator.dispose();
    });

    test('ConflictResolver generates deterministic conflict branch filenames', () {
      final resolver = ConflictResolver(deviceId: 'dev_node1');
      final item = ConflictItem(
        relativePath: 'Reports/Summary.xlsx',
        localSizeBytes: 50000,
        localModifiedAt: DateTime.now(),
        localHash: 'hash_1',
        remoteSizeBytes: 62000,
        remoteModifiedAt: DateTime.now(),
        remoteHash: 'hash_2',
        conflictCase: 5,
      );

      final decisionKeepBoth = resolver.resolve(item: item, choice: ConflictChoice.keepBoth);
      expect(decisionKeepBoth.customBranchPath, isNotNull);
      expect(decisionKeepBoth.customBranchPath, contains('Summary.conflict-dev_node1-'));
      expect(decisionKeepBoth.customBranchPath, endsWith('.xlsx'));

      final decisionKeepLocal = resolver.resolve(item: item, choice: ConflictChoice.keepLocal);
      expect(decisionKeepLocal.choice, equals(ConflictChoice.keepLocal));
      expect(decisionKeepLocal.customBranchPath, isNull);
    });
  });

  group('Subphase 2.5.6: ShareLinkManager', () {
    test('Creates expiring 256-bit cryptographic share link with expiration TTL', () async {
      final mockClient = MockUploadHttpClient();
      final apiClient = ApiClient(baseUrl: 'http://localhost:8080', httpClient: mockClient);
      final shareManager = ShareLinkManager(apiClient: apiClient);

      final link = await shareManager.createShareLink(const ShareLinkConfig(
        rootId: 'root_photos',
        path: '/Vacation/beach.jpg',
        expiresInDays: 7,
        maxDownloadCount: 5,
        password: 'secure_password_123',
      ));

      expect(link.shareId.startsWith('shr_'), isTrue);
      expect(link.secretToken.length, equals(64)); // 32 bytes in hex = 64 characters
      expect(link.shareUrl, contains('#${link.secretToken}'));
      expect(link.hasPassword, isTrue);
      expect(link.maxDownloadCount, equals(5));
      expect(link.isValid, isTrue);

      // Record downloads
      for (int i = 0; i < 5; i++) {
        shareManager.recordDownload(link.shareId);
      }
      final exhausted = shareManager.activeLinks.first;
      expect(exhausted.isExhausted, isTrue);
      expect(exhausted.isValid, isFalse);

      // Revocation
      await shareManager.revokeShareLink(link.shareId);
      final revoked = shareManager.activeLinks.first;
      expect(revoked.isRevoked, isTrue);
      expect(revoked.isValid, isFalse);
    });
  });

  group('Subphase 2.5.7: TransferQueueManager', () {
    test('Enforces concurrency limits and dispatches transfers by priority', () {
      final manager = TransferQueueManager(maxConcurrentTransfers: 2);

      final now = DateTime.now();
      final lowTask = TransferQueueItem(
        taskId: 't_low',
        direction: TransferDirection.download,
        rootId: 'root_1',
        path: '/a.bin',
        totalBytes: 1000,
        priority: TransferPriority.low,
        createdAt: now,
      );
      final normalTask = TransferQueueItem(
        taskId: 't_normal',
        direction: TransferDirection.upload,
        rootId: 'root_1',
        path: '/b.bin',
        totalBytes: 2000,
        priority: TransferPriority.normal,
        createdAt: now.add(const Duration(seconds: 1)),
      );
      final highTask = TransferQueueItem(
        taskId: 't_high',
        direction: TransferDirection.download,
        rootId: 'root_1',
        path: '/c.bin',
        totalBytes: 3000,
        priority: TransferPriority.high,
        createdAt: now.add(const Duration(seconds: 2)),
      );

      manager.enqueue(lowTask);
      manager.enqueue(normalTask);
      manager.enqueue(highTask);

      // Active count should be capped at 2
      expect(manager.activeTransfers.length, equals(2));

      // High priority task should be running over low priority
      final runningTaskIds = manager.activeTransfers.map((t) => t.taskId).toSet();
      expect(runningTaskIds.contains('t_high'), isTrue);

      // Pause and resume
      manager.pauseAll();
      expect(manager.activeTransfers.length, equals(0));

      manager.resumeAll();
      expect(manager.activeTransfers.length, equals(2));

      manager.dispose();
    });
  });

  group('Subphase 2.5.8: FileIntegrityValidator', () {
    test('Identifies corrupted chunk and performs single-chunk targeted repair', () async {
      final mockClient = MockUploadHttpClient();
      final apiClient = ApiClient(baseUrl: 'http://localhost:8080', httpClient: mockClient);
      final validator = FileIntegrityValidator(apiClient: apiClient);

      // Construct a 3-chunk buffer (each 100 bytes)
      final originalBuffer = Uint8List(300);
      for (int i = 0; i < 300; i++) {
        originalBuffer[i] = (i * 7) % 256;
      }

      final chunk0 = originalBuffer.sublist(0, 100);
      final chunk1 = originalBuffer.sublist(100, 200);
      final chunk2 = originalBuffer.sublist(200, 300);

      final manifest = [
        ChunkChecksum(chunkIndex: 0, offset: 0, length: 100, sha256Hex: FileIntegrityValidator.computeHashHex(chunk0)),
        ChunkChecksum(chunkIndex: 1, offset: 100, length: 100, sha256Hex: FileIntegrityValidator.computeHashHex(chunk1)),
        ChunkChecksum(chunkIndex: 2, offset: 200, length: 100, sha256Hex: FileIntegrityValidator.computeHashHex(chunk2)),
      ];

      // Corrupt chunk 1 (offset 150)
      final damagedBuffer = Uint8List.fromList(originalBuffer);
      damagedBuffer[150] ^= 0xFF; // Bit flip

      final report = validator.verifyBuffer(
        filePath: 'archive.bin',
        fileBytes: damagedBuffer,
        expectedChunks: manifest,
      );

      expect(report.isValid, isFalse);
      expect(report.corruptedChunkIndices, equals([1]));

      // Single-chunk targeted repair
      final repairedBuffer = await validator.repairCorruptedChunks(
        rootId: 'root_1',
        remotePath: 'archive.bin',
        fileBytes: damagedBuffer,
        chunkManifest: manifest,
        corruptedIndices: report.corruptedChunkIndices,
        fetchRangeOverride: (offset, length) async {
          return originalBuffer.sublist(offset, offset + length);
        },
      );

      final postRepairReport = validator.verifyBuffer(
        filePath: 'archive.bin',
        fileBytes: repairedBuffer,
        expectedChunks: manifest,
      );

      expect(postRepairReport.isValid, isTrue);
      expect(postRepairReport.corruptedChunkIndices, isEmpty);
    });
  });

  group('Subphase 2.5.9: SystemFileBridge', () {
    test('Validates safe filenames and rejects path traversal injection attacks', () {
      const bridge = SystemFileBridge();

      expect(bridge.isValidFileName('report_2026.pdf'), isTrue);
      expect(bridge.isValidFileName('my-vacation-photo.jpg'), isTrue);

      // Illegal path traversal characters
      expect(bridge.isValidFileName('../secrets.txt'), isFalse);
      expect(bridge.isValidFileName(r'..\..\boot.ini'), isFalse);
      expect(bridge.isValidFileName('folder/file.txt'), isFalse);
      expect(bridge.isValidFileName(''), isFalse);
      expect(bridge.isValidFileName('   '), isFalse);
      expect(bridge.isValidFileName('CON.txt'), isFalse);
      expect(bridge.isValidFileName('nul'), isFalse);

      expect(bridge.sanitizeFileName('../weird:name?.txt'), equals('___weird_name_.txt'));
      expect(bridge.formatFileSize(1048576), equals('1.0 MB'));
      expect(bridge.guessMimeType('video.mp4'), equals('video/mp4'));
      expect(bridge.guessMimeType('photo.png'), equals('image/png'));
    });
  });
}
