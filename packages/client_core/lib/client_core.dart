/// Universal Media Hub (UMH) Client Core Package
/// Shared models, Riverpod state management, API client, offline cache, networking, playback, sync, and OS transport.
library;

export 'src/models/auth.dart';
export 'src/models/storage.dart';
export 'src/models/media.dart';
export 'src/models/files.dart';
export 'src/models/streaming.dart';
export 'src/models/pairing.dart';

export 'src/api/api_exception.dart';
export 'src/api/api_client.dart';

export 'src/cache/cache_repository.dart';
export 'src/cache/drift_offline_cache.dart';

export 'src/network/connection_candidate.dart';
export 'src/network/happy_eyeballs_prober.dart';
export 'src/network/blind_relay_client.dart';
export 'src/network/mesh_transport_selector.dart';
export 'src/network/telemetry_ws_client.dart';

export 'src/playback/playback_engine.dart';
export 'src/playback/simulated_playback_bridge.dart';
export 'src/playback/webvtt_parser.dart';
export 'src/playback/playback_controller.dart';
export 'src/playback/bridges/media3_bridge.dart';
export 'src/playback/bridges/avplayer_bridge.dart';
export 'src/playback/bridges/mpv_bridge.dart';
export 'src/playback/bridges/media_kit_bridge.dart';
export 'src/playback/pip/pip_controller.dart';
export 'src/playback/pip/method_channel_pip_bridge.dart';
export 'src/playback/bif/bif_parser.dart';
export 'src/playback/bif/bif_scrubber.dart';
export 'src/playback/gestures/gesture_controller.dart';
export 'src/playback/audio/audio_track_manager.dart';
export 'src/playback/subtitles/styled_subtitle_renderer.dart';
export 'src/playback/recovery/playback_recovery_manager.dart';
export 'src/playback/recovery/multi_source_failover.dart';

export 'src/sync/encrypted_container.dart';
export 'src/sync/chacha20_poly1305.dart';
export 'src/sync/download_item.dart';
export 'src/sync/download_manager.dart';
export 'src/sync/sync_coordinator.dart';
export 'src/sync/chunked_uploader.dart';
export 'src/sync/resumable_downloader.dart';
export 'src/sync/blake3.dart';
export 'src/sync/selective_sync_coordinator.dart';
export 'src/sync/desktop_folder_sync.dart';
export 'src/sync/photo_backup_provider.dart';
export 'src/sync/offline_provider.dart';
export 'src/sync/conflict_resolver.dart';
export 'src/sync/transfer_queue_manager.dart';
export 'src/sync/unified_transfer_engine.dart';
export 'src/sync/integrity_validator.dart';

export 'src/files/file_explorer_controller.dart';
export 'src/files/media_preview_engine.dart';
export 'src/files/share_link_manager.dart';
export 'src/files/system_file_bridge.dart';

export 'src/os/media_transport.dart';
export 'src/os/desktop_window_tray.dart';
export 'src/os/profile_switcher_controller.dart';

export 'src/providers/auth_provider.dart';
export 'src/providers/storage_provider.dart';
export 'src/providers/media_provider.dart';
export 'src/providers/files_provider.dart';
export 'src/providers/player_provider.dart';
export 'src/providers/audio_player_provider.dart';
export 'src/providers/server_connection_provider.dart';
export 'src/providers/providers.dart';

export 'src/ui/responsive_breakpoints.dart';
export 'src/ui/umh_video_surface.dart';
export 'src/ui/offline_banner.dart';
export 'src/ui/server_connect_dialog.dart';
export 'src/ui/photo_gallery_view.dart';
export 'src/ui/music_player_view.dart';
export 'src/ui/file_transfers_and_shares.dart';
export 'src/ui/device_mesh_panel.dart';
