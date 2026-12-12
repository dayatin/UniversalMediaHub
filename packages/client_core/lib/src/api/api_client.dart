import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';
import 'package:http/http.dart' as http;
import 'api_exception.dart';
import '../models/auth.dart';
import '../models/storage.dart';
import '../models/media.dart';
import '../models/files.dart';
import '../models/streaming.dart';
import '../models/pairing.dart';

class ApiClient {
  String baseUrl;
  String? _accessToken;
  String? _refreshToken;
  final http.Client _httpClient;
  Completer<bool>? _refreshCompleter;

  ApiClient({
    required this.baseUrl,
    this._accessToken,
    this._refreshToken,
    http.Client? httpClient,
  })  : _httpClient = httpClient ?? http.Client();

  String get currentBaseUrl => baseUrl;
  String? get accessToken => _accessToken;
  String? get refreshToken => _refreshToken;

  void setTokens({required String accessToken, required String refreshToken}) {
    _accessToken = accessToken;
    _refreshToken = refreshToken;
  }

  void clearTokens() {
    _accessToken = null;
    _refreshToken = null;
  }

  void updateBaseUrl(String newBaseUrl) {
    baseUrl = newBaseUrl;
  }

  Map<String, String> _buildHeaders({String? contentType = 'application/json'}) {
    final headers = <String, String>{
      'Accept': 'application/json',
    };
    if (contentType != null) {
      headers['Content-Type'] = contentType;
    }
    if (_accessToken != null && _accessToken!.isNotEmpty) {
      headers['Authorization'] = 'Bearer $_accessToken';
    }
    return headers;
  }

  Future<dynamic> _send(
    String method,
    String path, {
    Map<String, dynamic>? queryParams,
    dynamic body,
    bool retryOn401 = true,
  }) async {
    final uri = Uri.parse('$baseUrl$path').replace(
      queryParameters: queryParams?.map((k, v) => MapEntry(k, v.toString())),
    );

    http.Response response;
    final headers = _buildHeaders();
    final bodyStr = body != null ? jsonEncode(body) : null;

    try {
      switch (method.toUpperCase()) {
        case 'GET':
          response = await _httpClient.get(uri, headers: headers);
          break;
        case 'POST':
          response = await _httpClient.post(uri, headers: headers, body: bodyStr);
          break;
        case 'PUT':
          response = await _httpClient.put(uri, headers: headers, body: bodyStr);
          break;
        case 'DELETE':
          response = await _httpClient.delete(uri, headers: headers, body: bodyStr);
          break;
        default:
          throw UnsupportedError('Unsupported HTTP method: $method');
      }
    } catch (e) {
      if (e is ApiException) rethrow;
      throw ApiException(
        statusCode: 0,
        errorCode: 'NETWORK_ERROR',
        message: 'Network request failed: $e',
      );
    }

    if (response.statusCode == 401 && retryOn401 && _refreshToken != null) {
      final refreshed = await _attemptTokenRefresh();
      if (refreshed) {
        return _send(method, path, queryParams: queryParams, body: body, retryOn401: false);
      }
    }

    if (response.statusCode >= 200 && response.statusCode < 300) {
      if (response.body.isEmpty) return null;
      try {
        return jsonDecode(response.body);
      } catch (_) {
        return response.body;
      }
    }

    // Parse error
    String errorCode = 'HTTP_${response.statusCode}';
    String errorMessage = response.reasonPhrase ?? 'Request failed';
    dynamic details;

    try {
      final errorJson = jsonDecode(response.body);
      if (errorJson is Map<String, dynamic>) {
        errorCode = errorJson['code'] as String? ??
            errorJson['error'] as String? ??
            errorCode;
        errorMessage = errorJson['message'] as String? ?? errorMessage;
        details = errorJson['details'];
      }
    } catch (_) {
      errorMessage = response.body.isNotEmpty ? response.body : errorMessage;
    }

    throw ApiException(
      statusCode: response.statusCode,
      errorCode: errorCode,
      message: errorMessage,
      details: details,
    );
  }

  Future<bool> _attemptTokenRefresh() async {
    if (_refreshCompleter != null) {
      return _refreshCompleter!.future;
    }

    _refreshCompleter = Completer<bool>();

    try {
      final uri = Uri.parse('$baseUrl/api/v1/auth/refresh');
      final res = await _httpClient.post(
        uri,
        headers: {'Content-Type': 'application/json', 'Accept': 'application/json'},
        body: jsonEncode({'refresh_token': _refreshToken}),
      );

      if (res.statusCode == 200) {
        final data = jsonDecode(res.body) as Map<String, dynamic>;
        final tokenPair = TokenPair.fromJson(data);
        setTokens(
          accessToken: tokenPair.accessToken,
          refreshToken: tokenPair.refreshToken,
        );
        _refreshCompleter!.complete(true);
        return true;
      } else {
        clearTokens();
        _refreshCompleter!.complete(false);
        return false;
      }
    } catch (_) {
      clearTokens();
      _refreshCompleter!.complete(false);
      return false;
    } finally {
      _refreshCompleter = null;
    }
  }

  Future<dynamic> get(String path, {Map<String, dynamic>? queryParams}) =>
      _send('GET', path, queryParams: queryParams);

  Future<dynamic> post(String path, {dynamic body, Map<String, dynamic>? queryParams}) =>
      _send('POST', path, queryParams: queryParams, body: body);

  Future<dynamic> put(String path, {dynamic body}) =>
      _send('PUT', path, body: body);

  Future<dynamic> delete(String path, {dynamic body}) =>
      _send('DELETE', path, body: body);

  Future<bool> putRaw(String path, Uint8List bytes, {Map<String, dynamic>? queryParams}) async {
    final uri = Uri.parse('$baseUrl$path').replace(
      queryParameters: queryParams?.map((k, v) => MapEntry(k, v.toString())),
    );
    final headers = _buildHeaders(contentType: 'application/octet-stream');
    final response = await _httpClient.put(uri, headers: headers, body: bytes);
    if (response.statusCode >= 200 && response.statusCode < 300) {
      return true;
    }
    throw ApiException(
      statusCode: response.statusCode,
      errorCode: 'UPLOAD_FAILED',
      message: 'Binary upload failed with status ${response.statusCode}',
    );
  }

  // --- Auth Endpoints ---

  Future<BootstrapStatus> getBootstrapStatus() async {
    final res = await get('/api/v1/system/info');
    return BootstrapStatus.fromJson(res as Map<String, dynamic>);
  }

  Future<TokenPair> bootstrap({
    required String bootstrapToken,
    required String username,
    required String password,
  }) async {
    final res = await post('/api/v1/auth/bootstrap', body: {
      'bootstrap_token': bootstrapToken,
      'username': username,
      'password': password,
    });
    final tokenPair = TokenPair.fromJson(res as Map<String, dynamic>);
    setTokens(accessToken: tokenPair.accessToken, refreshToken: tokenPair.refreshToken);
    return tokenPair;
  }

  Future<TokenPair> login({
    required String username,
    required String password,
    String? deviceName,
  }) async {
    final res = await post('/api/v1/auth/login', body: {
      'username': username,
      'password': password,
      'device_name': ?deviceName,
    });
    final tokenPair = TokenPair.fromJson(res as Map<String, dynamic>);
    setTokens(accessToken: tokenPair.accessToken, refreshToken: tokenPair.refreshToken);
    return tokenPair;
  }

  /// Claims a single-use 8-character Quick-Connect code (`XXXX-XXXX`) generated in the Hub Web UI.
  Future<TokenPair> claimQuickConnectCode({
    required String code,
    String? deviceName,
  }) async {
    final res = await post('/api/v1/pairing/quick-connect/claim', body: {
      'code': code.trim(),
      'device_name': ?deviceName,
    });
    final map = res as Map<String, dynamic>;
    final tokenPair = TokenPair.fromJson(map['token_pair'] as Map<String, dynamic>);
    setTokens(accessToken: tokenPair.accessToken, refreshToken: tokenPair.refreshToken);
    return tokenPair;
  }

  Future<Account> getMe() async {
    final res = await get('/api/v1/auth/me');
    return Account.fromJson(res as Map<String, dynamic>);
  }

  Future<TokenPair> switchProfile({
    required String profileId,
    String? pin,
  }) async {
    final res = await post('/api/v1/auth/profile/switch', body: {
      'profile_id': profileId,
      'pin': ?pin,
    });
    final tokenPair = TokenPair.fromJson(res as Map<String, dynamic>);
    setTokens(accessToken: tokenPair.accessToken, refreshToken: tokenPair.refreshToken);
    return tokenPair;
  }

  Future<void> logout() async {
    try {
      await post('/api/v1/auth/logout', body: {'refresh_token': _refreshToken});
    } finally {
      clearTokens();
    }
  }

  // --- Storage Endpoints ---

  Future<List<StorageRoot>> getRoots() async {
    final res = await get('/api/v1/storage/roots');
    final list = res as List<dynamic>? ?? [];
    return list.map((r) => StorageRoot.fromJson(r as Map<String, dynamic>)).toList();
  }

  Future<StorageTelemetry> getStorageTelemetry() async {
    final res = await get('/api/v1/storage/telemetry');
    return StorageTelemetry.fromJson(res as Map<String, dynamic>);
  }

  Future<RootProbeResult> probeRoot(String rootId) async {
    final res = await post('/api/v1/storage/roots/$rootId/probe');
    return RootProbeResult.fromJson(res as Map<String, dynamic>);
  }

  // --- Media Endpoints ---

  Future<List<Movie>> getMovies({String? genre, String? search}) async {
    final query = <String, dynamic>{};
    if (genre != null) query['genre'] = genre;
    if (search != null) query['q'] = search;
    final res = await get('/api/v1/media/movies', queryParams: query);
    final list = res as List<dynamic>? ?? [];
    return list.map((m) => Movie.fromJson(m as Map<String, dynamic>)).toList();
  }

  Future<List<Series>> getSeries({String? genre, String? search}) async {
    final query = <String, dynamic>{};
    if (genre != null) query['genre'] = genre;
    if (search != null) query['q'] = search;
    final res = await get('/api/v1/media/series', queryParams: query);
    final list = res as List<dynamic>? ?? [];
    return list.map((s) => Series.fromJson(s as Map<String, dynamic>)).toList();
  }

  Future<List<AudioTrack>> getTracks({String? artist, String? search}) async {
    final query = <String, dynamic>{};
    if (artist != null && artist.isNotEmpty) query['artist'] = artist;
    final res = await get('/api/v1/media/tracks', queryParams: query.isEmpty ? null : query);
    final list = res as List<dynamic>? ?? [];
    final tracks = list.map((t) => AudioTrack.fromJson(t as Map<String, dynamic>)).toList();
    if (search != null && search.trim().isNotEmpty) {
      final q = search.trim().toLowerCase();
      return tracks
          .where((t) =>
              t.title.toLowerCase().contains(q) ||
              t.artist.toLowerCase().contains(q) ||
              t.album.toLowerCase().contains(q))
          .toList();
    }
    return tracks;
  }

  Future<List<Photo>> getPhotos() async {
    final res = await get('/api/v1/media/photos');
    final list = res as List<dynamic>? ?? [];
    return list.map((p) => Photo.fromJson(p as Map<String, dynamic>)).toList();
  }

  Future<PhotoTimeline> getPhotoTimeline() async {
    final res = await get('/api/v1/media/photos/timeline');
    return PhotoTimeline.fromJson(res as Map<String, dynamic>);
  }

  String getPhotoThumbnailUrl(String photoId, {bool includeTokenQuery = true}) {
    return resolvePlaybackUri(
      '/api/v1/media/photos/${Uri.encodeComponent(photoId)}/thumbnail',
      includeTokenQuery: includeTokenQuery,
    );
  }

  String getPhotoFileUrl(String photoId, {bool includeTokenQuery = true}) {
    return resolvePlaybackUri(
      '/api/v1/media/photos/${Uri.encodeComponent(photoId)}/file',
      includeTokenQuery: includeTokenQuery,
    );
  }

  String getAudioStreamUrl(
    String trackId, {
    String versionId = 'default',
    bool includeTokenQuery = true,
  }) {
    return resolvePlaybackUri(
      '/api/v1/streaming/direct/${Uri.encodeComponent(trackId)}/${Uri.encodeComponent(versionId)}',
      includeTokenQuery: includeTokenQuery,
    );
  }

  Future<List<ContinueWatchingItem>> getContinueWatching() async {
    final res = await get('/api/v1/media/continue-watching');
    final list = res as List<dynamic>? ?? [];
    return list.map((c) => ContinueWatchingItem.fromJson(c as Map<String, dynamic>)).toList();
  }

  Future<List<NextUpItem>> getNextUp() async {
    final res = await get('/api/v1/media/next-up');
    final list = res as List<dynamic>? ?? [];
    return list.map((n) => NextUpItem.fromJson(n as Map<String, dynamic>)).toList();
  }

  Future<void> reportWatchProgress({
    required String mediaId,
    required int positionSeconds,
    required int durationSeconds,
  }) async {
    await post('/api/v1/media/watch-history/progress', body: {
      'media_id': mediaId,
      'position_secs': positionSeconds.toDouble(),
      'duration_secs': durationSeconds.toDouble(),
      'position_seconds': positionSeconds,
      'duration_seconds': durationSeconds,
    });
  }

  Future<Map<String, dynamic>?> getWatchProgress(String mediaId) async {
    try {
      final res = await get('/api/v1/media/watch-history/progress/$mediaId');
      return res as Map<String, dynamic>?;
    } on ApiException catch (e) {
      if (e.statusCode == 404) return null;
      rethrow;
    }
  }

  Future<void> triggerScan({bool deep = false}) async {
    await post('/api/v1/media/scan', body: {'deep_scan': deep});
  }

  Future<ScannerProgress> getScanStatus() async {
    final res = await get('/api/v1/media/scan/status');
    return ScannerProgress.fromJson(res as Map<String, dynamic>);
  }

  // --- Files Endpoints ---

  Future<List<FileNode>> browseFiles(String rootId, {String path = '/'}) async {
    final res = await get('/api/v1/files/browse', queryParams: {
      'root_id': rootId,
      'path': path,
    });
    List<dynamic> list;
    if (res is Map<String, dynamic>) {
      list = (res['entries'] as List<dynamic>?) ?? [];
    } else if (res is List<dynamic>) {
      list = res;
    } else {
      list = [];
    }
    return list.map((f) {
      final map = Map<String, dynamic>.from(f as Map<String, dynamic>);
      if (!map.containsKey('root_id') && !map.containsKey('rootId')) {
        map['root_id'] = rootId;
      }
      return FileNode.fromJson(map);
    }).toList();
  }

  Future<FileMetadata> getFileMetadata(String rootId, String path) async {
    final res = await get('/api/v1/files/metadata', queryParams: {
      'root_id': rootId,
      'path': path,
    });
    return FileMetadata.fromJson(res as Map<String, dynamic>);
  }

  Future<List<FileVersion>> getFileVersions(String rootId, String path) async {
    final res = await get('/api/v1/files/versions', queryParams: {
      'root_id': rootId,
      'path': path,
    });
    final list = res as List<dynamic>? ?? [];
    return list.map((v) => FileVersion.fromJson(v as Map<String, dynamic>)).toList();
  }

  Future<String> initUpload({
    required String rootId,
    required String targetPath,
    required int totalSizeBytes,
    required int totalChunks,
  }) async {
    final res = await post('/api/v1/files/upload/init', body: {
      'root_id': rootId,
      'target_path': targetPath,
      'total_size_bytes': totalSizeBytes,
      'total_chunks': totalChunks,
    });
    final map = res as Map<String, dynamic>;
    return (map['upload_id'] ?? map['uploadId']) as String;
  }

  Future<void> commitUpload(String uploadId, String expectedBlake3Hash) async {
    await post('/api/v1/files/upload/$uploadId/commit', body: {
      'expected_blake3_hash': expectedBlake3Hash,
    });
  }

  Future<UploadInitResponse> initUploadSession({
    required String rootId,
    required String path,
    required int totalSizeBytes,
    String? expectedBlake3,
    int? chunkSizeBytes,
  }) async {
    final res = await post('/api/v1/files/upload/init', body: {
      'root_id': rootId,
      'path': path,
      'total_size_bytes': totalSizeBytes,
      'expected_blake3': ?expectedBlake3,
      'chunk_size_bytes': ?chunkSizeBytes,
    });
    return UploadInitResponse.fromJson(res as Map<String, dynamic>);
  }

  Future<bool> uploadChunk({
    required String uploadId,
    required int chunkIndex,
    required int offset,
    required Uint8List bytes,
  }) async {
    return putRaw(
      '/api/v1/files/upload/$uploadId/chunk/$chunkIndex',
      bytes,
      queryParams: {'offset': offset},
    );
  }

  Future<UploadCommitResponse> commitUploadSession(String uploadId) async {
    final res = await post('/api/v1/files/upload/$uploadId/commit');
    return UploadCommitResponse.fromJson(res as Map<String, dynamic>);
  }

  Future<void> abortUploadSession(String uploadId) async {
    await delete('/api/v1/files/upload/$uploadId');
  }

  Future<void> createDirectory(String rootId, String path) async {
    await post('/api/v1/files/mkdir', body: {'root_id': rootId, 'path': path});
  }

  Future<void> deleteEntry(String rootId, String path) async {
    await delete('/api/v1/files/delete', body: {'root_id': rootId, 'path': path});
  }

  Future<void> renameEntry(String rootId, String sourcePath, String destinationPath) async {
    await post('/api/v1/files/rename', body: {
      'root_id': rootId,
      'source_path': sourcePath,
      'destination_path': destinationPath,
    });
  }

  Future<void> copyEntry(String rootId, String sourcePath, String destinationPath) async {
    await post('/api/v1/files/copy', body: {
      'root_id': rootId,
      'source_path': sourcePath,
      'destination_path': destinationPath,
    });
  }

  String getFileDownloadUrl(String rootId, String path, {bool inline = false, bool includeTokenQuery = true}) {
    final baseUri = Uri.parse('$baseUrl/api/v1/files/download').replace(
      queryParameters: {
        'root_id': rootId,
        'path': path,
        if (inline) 'inline': 'true',
      },
    );
    return resolvePlaybackUri(baseUri.toString(), includeTokenQuery: includeTokenQuery);
  }

  Future<ResumableDownloadChunk> downloadFileRange({
    required String rootId,
    required String path,
    required int startByte,
    int? endByte,
  }) async {
    final uri = Uri.parse('$baseUrl/api/v1/files/download').replace(
      queryParameters: {'root_id': rootId, 'path': path},
    );
    final headers = _buildHeaders(contentType: null);
    headers['Range'] = endByte != null ? 'bytes=$startByte-$endByte' : 'bytes=$startByte-';

    final response = await _httpClient.get(uri, headers: headers);
    if (response.statusCode != 200 && response.statusCode != 206) {
      throw ApiException(
        statusCode: response.statusCode,
        errorCode: 'DOWNLOAD_FAILED',
        message: 'Range download failed with status ${response.statusCode}',
      );
    }

    int totalBytes = startByte + response.bodyBytes.length;
    final contentRange = response.headers['content-range'];
    if (contentRange != null) {
      final slashIdx = contentRange.lastIndexOf('/');
      if (slashIdx != -1) {
        final parsedTotal = int.tryParse(contentRange.substring(slashIdx + 1).trim());
        if (parsedTotal != null) {
          totalBytes = parsedTotal;
        }
      }
    } else if (response.statusCode == 200) {
      final contentLen = int.tryParse(response.headers['content-length'] ?? '');
      if (contentLen != null) {
        totalBytes = contentLen;
      }
    }

    final downloadedSoFar = startByte + response.bodyBytes.length;
    final isComplete = response.statusCode == 200 || downloadedSoFar >= totalBytes || response.bodyBytes.isEmpty;

    return ResumableDownloadChunk(
      bytes: response.bodyBytes,
      startByte: startByte,
      totalBytes: totalBytes,
      isComplete: isComplete,
    );
  }

  Future<ServerShareLink> createServerShareLink({
    required String rootId,
    required String path,
    String? password,
    int? expiresInHours,
    int? maxDownloads,
    String? label,
  }) async {
    final res = await post('/api/v1/shares', body: {
      'root_id': rootId,
      'path': path,
      if (password != null && password.isNotEmpty) 'password': password,
      'expires_in_hours': ?expiresInHours,
      'max_downloads': ?maxDownloads,
      if (label != null && label.isNotEmpty) 'label': label,
    });
    return ServerShareLink.fromJson(res as Map<String, dynamic>);
  }

  Future<List<ServerShareLink>> listServerShareLinks({String? rootId, String? path}) async {
    final query = <String, dynamic>{};
    if (rootId != null) query['root_id'] = rootId;
    if (path != null) query['path'] = path;
    final res = await get('/api/v1/shares', queryParams: query.isEmpty ? null : query);
    final list = res as List<dynamic>? ?? [];
    return list.map((e) => ServerShareLink.fromJson(e as Map<String, dynamic>)).toList();
  }

  Future<void> revokeServerShareLink(String shareId) async {
    await delete('/api/v1/shares/${Uri.encodeComponent(shareId)}');
  }

  // --- Streaming Endpoints ---

  Map<String, dynamic> buildDefaultClientProfile({
    int? maxBitrateBps,
    String platform = 'DesktopMpv',
  }) {
    final isApple = platform == 'IosNative' || platform == 'MacNative' || platform == 'AppleTvNative';
    return {
      'client_id': platform == 'DesktopMpv' ? 'umh-flutter-mpv' : 'umh-flutter-${platform.toLowerCase()}',
      'platform': platform,
      'supported_containers': isApple
          ? ['mp4', 'mov', 'm4v', 'hls', 'mkv']
          : ['mkv', 'mp4', 'webm', 'avi', 'mov', 'ts', 'hls', 'flv'],
      'supported_video_codecs': ['h264', 'hevc', 'av1', 'vp9', 'mpeg4'],
      'supported_audio_codecs': ['Aac', 'Ac3', 'Eac3', 'Dts', 'TrueHd', 'Flac', 'Opus', 'Mp3', 'Vorbis', 'Pcm'],
      'supported_subtitle_codecs': ['SubRip', 'Ass', 'WebVtt', 'Pgs', 'VobSub', 'DvbSub'],
      'supported_hdr_formats': ['Sdr', 'Hdr10', 'Hdr10Plus', 'DolbyVision', 'Hlg'],
      'max_resolution': 'Res2160p_4K',
      'max_bitrate_kbps': maxBitrateBps != null && maxBitrateBps > 0 ? (maxBitrateBps ~/ 1000) : null,
      'max_audio_channels': 'Surround71',
    };
  }

  Map<String, dynamic> buildFallbackMediaVersion({
    required String versionId,
    String fileId = '',
    String container = 'mkv',
    String videoCodec = 'hevc',
    int width = 1920,
    int height = 1080,
    int bitrateKbps = 8000,
  }) {
    return {
      'version_id': versionId,
      'file_id': fileId,
      'host_id': 'local-hub',
      'resolution': height >= 2000 ? 'Res2160p_4K' : (height >= 1000 ? 'Res1080p' : 'Res720p'),
      'width': width,
      'height': height,
      'video_codec': videoCodec,
      'bitrate_kbps': bitrateKbps,
      'hdr': 'Sdr',
      'frame_rate': 24.0,
      'audio_streams': [
        {
          'stream_index': 1,
          'codec': 'Aac',
          'channels': 'Stereo',
          'language': 'eng',
          'title': 'Stereo',
          'is_default': true,
        }
      ],
      'subtitle_streams': <dynamic>[],
      'edition': container,
    };
  }

  Future<PlaybackDecision> evaluatePlaybackDecision({
    required String mediaId,
    required int maxBitrateBps,
    required String clientCodec,
    String versionId = 'v1',
    String clientPlatform = 'DesktopMpv',
    Map<String, dynamic>? mediaVersion,
  }) async {
    final res = await post('/api/v1/streaming/decision', body: {
      'media_id': mediaId,
      'max_bitrate_bps': maxBitrateBps,
      'client_codec': clientCodec,
      'client_profile': buildDefaultClientProfile(
        maxBitrateBps: maxBitrateBps,
        platform: clientPlatform,
      ),
      'media_version': mediaVersion ??
          buildFallbackMediaVersion(
            versionId: versionId,
            bitrateKbps: (maxBitrateBps ~/ 1000).clamp(1500, 80000),
          ),
      'options': {
        'has_gpu_accel': true,
        'target_max_bitrate_kbps': (maxBitrateBps ~/ 1000).clamp(500, 120000),
      },
    });
    return PlaybackDecision.fromJson(res as Map<String, dynamic>);
  }

  Future<StreamingSession> startStreamingSession({
    required String mediaId,
    required int startPositionSeconds,
    String versionId = 'v1',
    int? durationSeconds,
    int? maxBitrateBps,
    String clientPlatform = 'DesktopMpv',
    String? replaceSessionId,
    Map<String, dynamic>? fallbackVersion,
  }) async {
    final res = await post('/api/v1/streaming/sessions', body: {
      'media_id': mediaId,
      'version_id': versionId,
      'client_profile': buildDefaultClientProfile(
        maxBitrateBps: maxBitrateBps,
        platform: clientPlatform,
      ),
      'options': {
        'has_gpu_accel': true,
        if (maxBitrateBps != null && maxBitrateBps > 0)
          'target_max_bitrate_kbps': maxBitrateBps ~/ 1000,
      },
      if (durationSeconds != null && durationSeconds > 0) 'duration_secs': durationSeconds,
      'start_secs': startPositionSeconds.toDouble(),
      'replace_session_id': ?replaceSessionId,
      'fallback_version': ?fallbackVersion,
    });
    return StreamingSession.fromJson(res as Map<String, dynamic>);
  }

  Future<void> sendHeartbeat(
    String sessionId,
    int currentPositionSeconds, {
    bool isPaused = false,
  }) async {
    await post('/api/v1/streaming/sessions/$sessionId/heartbeat', body: {
      'position_secs': currentPositionSeconds.toDouble(),
      'is_paused': isPaused,
    });
  }

  Future<void> terminateStreamingSession(String sessionId) async {
    await delete('/api/v1/streaming/sessions/$sessionId');
  }

  String resolvePlaybackUri(String pathOrUrl, {bool includeTokenQuery = true}) {
    final trimmed = pathOrUrl.trim();
    final raw = trimmed.startsWith('http://') || trimmed.startsWith('https://')
        ? trimmed
        : '$baseUrl${trimmed.startsWith('/') ? trimmed : '/$trimmed'}';
    if (!includeTokenQuery || _accessToken == null || _accessToken!.isEmpty) {
      return raw;
    }
    final uri = Uri.parse(raw);
    if (uri.queryParameters.containsKey('token')) {
      return raw;
    }
    return uri.replace(
      queryParameters: {
        ...uri.queryParameters,
        'token': _accessToken!,
      },
    ).toString();
  }

  Map<String, String> playbackHttpHeaders() {
    if (_accessToken != null && _accessToken!.isNotEmpty) {
      return {'Authorization': 'Bearer $_accessToken'};
    }
    return const {};
  }

  String getHlsMasterPlaylistUrl(String sessionId, {bool includeTokenQuery = false}) {
    return resolvePlaybackUri(
      '/api/v1/streaming/hls/$sessionId/master.m3u8',
      includeTokenQuery: includeTokenQuery,
    );
  }

  String getHlsVariantPlaylistUrl(
    String sessionId,
    int tierIndex, {
    bool includeTokenQuery = true,
  }) {
    return resolvePlaybackUri(
      '/api/v1/streaming/hls/$sessionId/stream_$tierIndex/index.m3u8',
      includeTokenQuery: includeTokenQuery,
    );
  }

  String getDirectStreamUrl(
    String mediaId, {
    String versionId = 'v1',
    bool includeTokenQuery = true,
  }) {
    return resolvePlaybackUri(
      '/api/v1/streaming/direct/$mediaId/$versionId',
      includeTokenQuery: includeTokenQuery,
    );
  }

  String getSubtitleDeliveryUrl(
    String mediaId,
    int streamIndex, {
    bool includeTokenQuery = true,
  }) {
    return resolvePlaybackUri(
      '/api/v1/streaming/subtitles/$mediaId/$streamIndex',
      includeTokenQuery: includeTokenQuery,
    );
  }

  // --- Pairing Endpoints ---

  Future<PairingChallenge> initiatePairing({
    required String clientPublicKeyHex,
    required String clientRole,
  }) async {
    final res = await post('/api/v1/pairing/challenges', body: {
      'client_public_key': clientPublicKeyHex,
      'role': clientRole,
    });
    return PairingChallenge.fromJson(res as Map<String, dynamic>);
  }

  Future<List<EnrolledDevice>> getEnrolledDevices() async {
    final res = await get('/api/v1/devices');
    final list = res as List<dynamic>? ?? [];
    return list.map((d) => EnrolledDevice.fromJson(d as Map<String, dynamic>)).toList();
  }

  Future<void> revokeDevice(String deviceId) async {
    await delete('/api/v1/devices/$deviceId');
  }

  // --- Cross-Device BLAKE3 Delta Sync Endpoints ---

  Future<SyncManifest> getSyncManifest(
    String rootId, {
    String prefix = '/',
    int? chunkSize,
  }) async {
    final res = await get(
      '/api/v1/sync/manifest',
      queryParams: {
        'root_id': rootId,
        'prefix': prefix,
        'chunk_size': ?chunkSize,
      },
    );
    return SyncManifest.fromJson(res as Map<String, dynamic>);
  }

  Future<SyncDeltaPullResponse> pullSyncDelta({
    required String rootId,
    required String path,
    List<int>? chunks,
    int? chunkSize,
  }) async {
    final res = await get(
      '/api/v1/sync/delta',
      queryParams: {
        'root_id': rootId,
        'path': path,
        if (chunks != null && chunks.isNotEmpty) 'chunks': chunks.join(','),
        'chunk_size': ?chunkSize,
      },
    );
    return SyncDeltaPullResponse.fromJson(res as Map<String, dynamic>);
  }

  Future<SyncDeltaUploadResponse> pushSyncDelta(
    SyncDeltaUploadRequest request,
  ) async {
    final res = await post('/api/v1/sync/delta', body: request.toJson());
    return SyncDeltaUploadResponse.fromJson(res as Map<String, dynamic>);
  }
}
