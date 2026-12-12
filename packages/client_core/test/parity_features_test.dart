import 'dart:typed_data';
import 'package:client_core/client_core.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

class _ParityFakeApiClient extends ApiClient {
  _ParityFakeApiClient() : super(baseUrl: 'http://127.0.0.1:8080', accessToken: 'tok_parity');

  final List<ServerShareLink> createdShares = [];
  final Map<String, Uint8List> uploadedChunks = {};
  final Uint8List downloadablePayload = Uint8List.fromList(List<int>.generate(15, (i) => i + 1));

  @override
  Future<List<Movie>> getMovies({String? genre, String? search}) async => const [];

  @override
  Future<List<Series>> getSeries({String? genre, String? search}) async => const [];

  @override
  Future<List<ContinueWatchingItem>> getContinueWatching() async => const [];

  @override
  Future<List<NextUpItem>> getNextUp() async => const [];

  @override
  Future<List<AudioTrack>> getTracks({String? artist, String? search}) async {
    return [
      AudioTrack.fromJson({
        'id': 'trk-1',
        'file_id': '/music/01_synth.flac',
        'title': 'Neon Horizon',
        'artist': 'Synthwave Crew',
        'album': 'Midnight Drive',
        'track_number': 1,
        'duration_secs': 215,
      }),
      AudioTrack.fromJson({
        'id': 'trk-2',
        'file_id': '/music/02_echo.flac',
        'title': 'Solar Echo',
        'artist': 'Synthwave Crew',
        'album': 'Midnight Drive',
        'track_number': 2,
        'duration_secs': 190,
      }),
    ];
  }

  @override
  Future<PhotoTimeline> getPhotoTimeline() async {
    return PhotoTimeline.fromJson({
      'total': 1,
      'gps_count': 1,
      'buckets': [
        {
          'key': '2026-12-10',
          'year': 2026,
          'month': 12,
          'day': 10,
          'label': '2026-12-10',
          'month_key': '2026-12',
          'count': 1,
          'start_index': 0,
        }
      ],
      'photos': [
        {
          'id': 'ph-1',
          'file_id': '/photos/beach.jpg',
          'title': 'Beach Sunset.jpg',
          'date_taken': '2026-12-10T17:30:00Z',
          'width': 4032,
          'height': 3024,
          'camera_make': 'Google',
          'camera_model': 'Pixel 9 Pro',
          'has_gps': true,
          'gps_latitude': 37.422,
          'gps_longitude': -122.084,
        }
      ],
    });
  }

  @override
  Future<List<FileNode>> browseFiles(String rootId, {String path = '/'}) async => const [];

  @override
  Future<UploadInitResponse> initUploadSession({
    required String rootId,
    required String path,
    required int totalSizeBytes,
    String? expectedBlake3,
    int? chunkSizeBytes,
  }) async {
    return UploadInitResponse(
      uploadId: 'up_test_1',
      rootId: rootId,
      path: path,
      chunkSizeBytes: chunkSizeBytes ?? 4,
      totalSizeBytes: totalSizeBytes,
    );
  }

  @override
  Future<bool> uploadChunk({
    required String uploadId,
    required int chunkIndex,
    required int offset,
    required Uint8List bytes,
  }) async {
    uploadedChunks['$uploadId:$chunkIndex'] = bytes;
    return true;
  }

  @override
  Future<UploadCommitResponse> commitUploadSession(String uploadId) async {
    return UploadCommitResponse(
      path: '/uploaded.bin',
      sizeBytes: uploadedChunks.values.fold<int>(0, (sum, b) => sum + b.length),
      blake3Hex: 'abc123',
      modifiedEpochSecs: 1700000000,
    );
  }

  @override
  Future<ResumableDownloadChunk> downloadFileRange({
    required String rootId,
    required String path,
    required int startByte,
    int? endByte,
  }) async {
    final total = downloadablePayload.length;
    final actualEnd = endByte == null ? total - 1 : endByte.clamp(startByte, total - 1);
    final slice = Uint8List.sublistView(downloadablePayload, startByte, actualEnd + 1);
    final isComplete = (actualEnd + 1) >= total;
    return ResumableDownloadChunk(
      bytes: slice,
      startByte: startByte,
      totalBytes: total,
      isComplete: isComplete,
    );
  }

  @override
  Future<ServerShareLink> createServerShareLink({
    required String rootId,
    required String path,
    String? password,
    int? expiresInHours,
    int? maxDownloads,
    String? label,
  }) async {
    final link = ServerShareLink(
      shareId: 'shr_${createdShares.length + 1}',
      token: 'umhs_tok_${createdShares.length + 1}',
      shareUrl: '/s/umhs_tok_${createdShares.length + 1}',
      rootId: rootId,
      vfsPath: path,
      entryKind: 'file',
      targetName: path.split('/').last,
      label: label,
      hasPassword: password != null && password.isNotEmpty,
      maxDownloads: maxDownloads,
      downloadCount: 0,
      remainingDownloads: maxDownloads,
      createdAtEpochSecs: 1700000000,
      expiresAtEpochSecs: expiresInHours != null ? 1700000000 + expiresInHours * 3600 : null,
      status: 'active',
    );
    createdShares.insert(0, link);
    return link;
  }

  @override
  Future<List<ServerShareLink>> listServerShareLinks({String? rootId, String? path}) async {
    return List<ServerShareLink>.from(createdShares);
  }

  @override
  Future<void> revokeServerShareLink(String shareId) async {
    final idx = createdShares.indexWhere((s) => s.shareId == shareId);
    if (idx >= 0) {
      final old = createdShares[idx];
      createdShares[idx] = ServerShareLink(
        shareId: old.shareId,
        token: old.token,
        shareUrl: old.shareUrl,
        rootId: old.rootId,
        vfsPath: old.vfsPath,
        entryKind: old.entryKind,
        targetName: old.targetName,
        label: old.label,
        hasPassword: old.hasPassword,
        maxDownloads: old.maxDownloads,
        downloadCount: old.downloadCount,
        remainingDownloads: old.remainingDownloads,
        createdAtEpochSecs: old.createdAtEpochSecs,
        expiresAtEpochSecs: old.expiresAtEpochSecs,
        revokedAtEpochSecs: 1700000500,
        status: 'revoked',
      );
    }
  }
}

void main() {
  test('Subphase 5.1.1: MediaNotifier loads photo timeline and music tracks', () async {
    final fakeApi = _ParityFakeApiClient();
    final container = ProviderContainer(
      overrides: [
        apiClientProvider.overrideWithValue(fakeApi),
        cacheRepositoryProvider.overrideWithValue(InMemoryOfflineCacheRepository()),
      ],
    );
    addTearDown(container.dispose);

    await container.read(mediaNotifierProvider.notifier).loadAll();
    final state = container.read(mediaNotifierProvider);

    expect(state.tracks.length, 2);
    expect(state.tracks.first.title, 'Neon Horizon');
    expect(state.tracks.first.durationSeconds, 215);
    expect(state.photos.length, 1);
    expect(state.photos.first.filename, 'Beach Sunset.jpg');
    expect(state.photos.first.hasGps, isTrue);
    expect(state.photoTimeline?.buckets.first.label, '2026-12-10');
  });

  test('Subphase 5.1.1: AudioPlayerNotifier manages queue, play/pause, repeat, and next/previous',
      () async {
    final fakeApi = _ParityFakeApiClient();
    final container = ProviderContainer(
      overrides: [
        apiClientProvider.overrideWithValue(fakeApi),
        playbackBridgeFactoryProvider.overrideWithValue(() => SimulatedPlaybackBridge()),
      ],
    );
    addTearDown(container.dispose);

    final tracks = await fakeApi.getTracks();
    final notifier = container.read(audioPlayerProvider.notifier);

    await notifier.playTrack(tracks.first, queue: tracks);
    var audioState = container.read(audioPlayerProvider);
    expect(audioState.isActive, isTrue);
    expect(audioState.currentTrack?.id, 'trk-1');
    expect(audioState.isPlaying, isTrue);

    await notifier.togglePlayPause();
    expect(container.read(audioPlayerProvider).isPlaying, isFalse);

    await notifier.next();
    audioState = container.read(audioPlayerProvider);
    expect(audioState.currentTrack?.id, 'trk-2');

    await notifier.previous();
    expect(container.read(audioPlayerProvider).currentTrack?.id, 'trk-1');

    notifier.cycleRepeatMode();
    expect(container.read(audioPlayerProvider).repeatMode, AudioRepeatMode.all);

    await notifier.stop();
    expect(container.read(audioPlayerProvider).isActive, isFalse);
  });

  test('Subphase 5.1.1: ResumableDownloader pauses and resumes byte-range transfers without losing chunks',
      () async {
    final fakeApi = _ParityFakeApiClient();
    final dl = ResumableDownloader(
      apiClient: fakeApi,
      taskId: 'dl_1',
      rootId: 'root_docs',
      path: '/archive.bin',
      expectedTotalBytes: 15,
      chunkSizeBytes: 5,
    );

    final statuses = <ResumableDownloadStatus>[];
    var pausedOnce = false;
    final sub = dl.progressStream.listen((p) {
      statuses.add(p.status);
      if (!pausedOnce &&
          p.bytesDownloaded == 5 &&
          p.status == ResumableDownloadStatus.downloading) {
        pausedOnce = true;
        dl.pause();
      }
    });

    final firstBytes = await dl.start();
    expect(firstBytes.length, 5);
    expect(dl.currentProgress.status, ResumableDownloadStatus.paused);

    final completedBytes = await dl.resume();
    expect(completedBytes, fakeApi.downloadablePayload);
    expect(dl.currentProgress.status, ResumableDownloadStatus.completed);
    expect(statuses, contains(ResumableDownloadStatus.paused));

    await sub.cancel();
    await dl.dispose();
  });

  test('Subphase 5.1.1: FilesNotifier performs chunked upload, resumable download, and share lifecycle',
      () async {
    final fakeApi = _ParityFakeApiClient();
    final container = ProviderContainer(
      overrides: [
        apiClientProvider.overrideWithValue(fakeApi),
      ],
    );
    addTearDown(container.dispose);

    final filesNotifier = container.read(filesNotifierProvider.notifier);
    await filesNotifier.selectRoot('root_media');

    final commit = await filesNotifier.uploadBytes(
      fileName: 'clip.bin',
      bytes: Uint8List.fromList([1, 2, 3, 4, 5, 6]),
      chunkSizeBytes: 3,
    );
    expect(commit, isNotNull);
    expect(fakeApi.uploadedChunks.length, 2);

    final downloaded = await filesNotifier.downloadFile(
      node: FileNode(
        id: 'n1',
        rootId: 'root_media',
        path: '/archive.bin',
        name: 'archive.bin',
        type: FileNodeType.file,
        sizeBytes: 15,
        modifiedAt: DateTime(2026, 12, 10),
      ),
      chunkSizeBytes: 5,
    );
    expect(downloaded, fakeApi.downloadablePayload);
    expect(container.read(filesNotifierProvider).transfers.length, 2);

    final createdShare = await filesNotifier.createExpiringShareLink(
      path: '/archive.bin',
      expiresInHours: 24,
      maxDownloads: 3,
      password: 'secret',
      label: 'Client Transfer',
    );
    expect(createdShare, isNotNull);
    expect(createdShare!.hasPassword, isTrue);
    expect(createdShare.maxDownloads, 3);
    expect(container.read(filesNotifierProvider).shareLinks.length, 1);

    final revoked = await filesNotifier.revokeShareLink(createdShare.shareId);
    expect(revoked, isTrue);
    expect(container.read(filesNotifierProvider).shareLinks.first.status, 'revoked');
  });
}
