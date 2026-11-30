import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../api/api_client.dart';
import '../cache/cache_repository.dart';
import 'auth_provider.dart';
import 'storage_provider.dart';
import 'media_provider.dart';
import 'files_provider.dart';
import 'player_provider.dart';

final serverUrlProvider = Provider<String>((ref) => 'http://127.0.0.1:8080');

final cacheRepositoryProvider = Provider<OfflineCacheRepository>((ref) {
  return InMemoryOfflineCacheRepository();
});

final apiClientProvider = Provider<ApiClient>((ref) {
  final baseUrl = ref.watch(serverUrlProvider);
  return ApiClient(baseUrl: baseUrl);
});

final authNotifierProvider = NotifierProvider<AuthNotifier, AuthState>(AuthNotifier.new);

final storageNotifierProvider = NotifierProvider<StorageNotifier, StorageState>(StorageNotifier.new);

final mediaNotifierProvider = NotifierProvider<MediaNotifier, MediaState>(MediaNotifier.new);

final filesNotifierProvider = NotifierProvider<FilesNotifier, FilesState>(FilesNotifier.new);

final playerNotifierProvider = NotifierProvider<PlayerNotifier, PlayerState>(PlayerNotifier.new);
