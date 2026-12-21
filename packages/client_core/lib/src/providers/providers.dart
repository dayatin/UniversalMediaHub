import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../api/api_client.dart';
import '../cache/cache_repository.dart';
import '../cache/drift_offline_cache.dart';
import '../files/system_file_bridge.dart';
import '../os/desktop_window_tray.dart';
import '../playback/bridges/media_kit_bridge.dart';
import '../playback/playback_engine.dart';
import '../sync/desktop_folder_sync.dart';
import '../sync/download_manager.dart';
import '../sync/offline_provider.dart';
import '../sync/photo_backup_provider.dart';
import '../sync/unified_transfer_engine.dart';
import 'auth_provider.dart';
import 'storage_provider.dart';
import 'media_provider.dart';
import 'files_provider.dart';
import 'player_provider.dart';
import 'audio_player_provider.dart';
import 'server_connection_provider.dart';

typedef PlaybackBridgeFactory = NativePlaybackBridge Function();

final serverConnectionProvider =
    NotifierProvider<ServerConnectionNotifier, ServerConnectionState>(
  ServerConnectionNotifier.new,
);

final serverUrlProvider = Provider<String>((ref) {
  return ref.watch(serverConnectionProvider).serverUrl;
});

final cacheRepositoryProvider = Provider<OfflineCacheRepository>((ref) {
  final repo = DriftOfflineCacheRepository();
  ref.onDispose(() {
    repo.close();
  });
  return repo;
});

final offlineDownloadManagerProvider = Provider<OfflineDownloadManager>((ref) {
  final cache = ref.watch(cacheRepositoryProvider);
  final manager = OfflineDownloadManager(cacheRepository: cache);
  ref.onDispose(manager.dispose);
  return manager;
});

final offlineModeProvider =
    NotifierProvider<OfflineModeNotifier, OfflineModeState>(
  OfflineModeNotifier.new,
);

final playbackBridgeFactoryProvider = Provider<PlaybackBridgeFactory>((ref) {
  return () => MediaKitPlaybackBridge();
});

final apiClientProvider = Provider<ApiClient>((ref) {
  return ApiClient(baseUrl: normalizeServerUrl(kCompiledDefaultServerUrl));
});

final authNotifierProvider = NotifierProvider<AuthNotifier, AuthState>(AuthNotifier.new);

final storageNotifierProvider = NotifierProvider<StorageNotifier, StorageState>(StorageNotifier.new);

final mediaNotifierProvider = NotifierProvider<MediaNotifier, MediaState>(MediaNotifier.new);

final filesNotifierProvider = NotifierProvider<FilesNotifier, FilesState>(FilesNotifier.new);

final playerNotifierProvider = NotifierProvider<PlayerNotifier, PlayerState>(PlayerNotifier.new);

final audioPlayerProvider =
    NotifierProvider<AudioPlayerNotifier, AudioPlayerState>(AudioPlayerNotifier.new);

final desktopWindowTrayBridgeProvider = Provider<DesktopWindowTrayBridge>((ref) {
  return MethodChannelDesktopWindowTrayBridge();
});

final desktopWindowTrayProvider =
    NotifierProvider<DesktopWindowTrayNotifier, DesktopWindowState>(
  DesktopWindowTrayNotifier.new,
);

final backgroundBackupSchedulerProvider = Provider<BackgroundBackupScheduler>((ref) {
  return MethodChannelBackgroundBackupScheduler();
});

final nativeMediaScannerProvider = Provider<NativeMediaScanner>((ref) {
  return MethodChannelNativeMediaScanner();
});

final osFilePickerProvider = Provider<OsFilePicker>((ref) {
  return const SystemOsFilePicker();
});

final photoBackupProvider =
    NotifierProvider<PhotoBackupNotifier, PhotoBackupState>(
  PhotoBackupNotifier.new,
);

final folderSyncProvider =
    NotifierProvider<DesktopFolderSyncNotifier, DesktopFolderSyncState>(
  DesktopFolderSyncNotifier.new,
);

final unifiedTransferEngineProvider = Provider<UnifiedTransferEngine>((ref) {
  final engine = UnifiedTransferEngine(apiClient: ref.read(apiClientProvider));
  ref.onDispose(engine.dispose);
  return engine;
});
