import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../providers/providers.dart';

/// Shared compact connectivity banner shown when Airplane/Offline mode is active
/// or offline watch-progress entries are queued for reconnect synchronization.
class OfflineStatusBanner extends ConsumerWidget {
  final Color accentColor;
  final VoidCallback? onOpenDownloads;

  const OfflineStatusBanner({
    super.key,
    this.accentColor = const Color(0xFF00E5FF),
    this.onOpenDownloads,
  });

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final offlineState = ref.watch(offlineModeProvider);
    if (!offlineState.isOffline &&
        offlineState.pendingWatchCount == 0 &&
        !offlineState.isSyncing) {
      return const SizedBox.shrink();
    }

    final completed = offlineState.completedDownloadsCount;
    final statusText = offlineState.isOffline
        ? 'Offline Mode • $completed cached item(s) ready • ${offlineState.pendingWatchCount} progress queued'
        : offlineState.isSyncing
            ? 'Syncing queued watch progress...'
            : '${offlineState.pendingWatchCount} offline watch bookmark(s) pending sync';

    return Container(
      width: double.infinity,
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
      color: offlineState.isOffline
          ? const Color(0xFF2B2111)
          : const Color(0xFF102A38),
      child: Row(
        children: [
          Icon(
            offlineState.isOffline ? Icons.cloud_off : Icons.cloud_sync,
            size: 16,
            color: offlineState.isOffline ? const Color(0xFFF59E0B) : accentColor,
          ),
          const SizedBox(width: 8),
          Expanded(
            child: Text(
              statusText,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: const TextStyle(
                color: Color(0xFFF9FAFB),
                fontSize: 12,
                fontWeight: FontWeight.w600,
              ),
            ),
          ),
          if (onOpenDownloads != null)
            TextButton(
              onPressed: onOpenDownloads,
              child: Text(
                'Downloads',
                style: TextStyle(color: accentColor, fontSize: 12),
              ),
            ),
          TextButton(
            onPressed: offlineState.isSyncing
                ? null
                : () => ref.read(offlineModeProvider.notifier).reconnectAndSync(),
            child: Text(
              offlineState.isOffline ? 'Reconnect' : 'Sync Now',
              style: TextStyle(color: accentColor, fontSize: 12, fontWeight: FontWeight.bold),
            ),
          ),
        ],
      ),
    );
  }
}
