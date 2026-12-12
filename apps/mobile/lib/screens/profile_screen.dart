import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/app_theme.dart';

class ProfileScreen extends ConsumerWidget {
  const ProfileScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final authState = ref.watch(authNotifierProvider);
    final connState = ref.watch(serverConnectionProvider);
    final backupState = ref.watch(photoBackupProvider);
    final offlineState = ref.watch(offlineModeProvider);

    return Scaffold(
      appBar: AppBar(
        title: const Text('Account & Profiles'),
      ),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          // Account & Hub Domain Summary Card
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16.0),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      CircleAvatar(
                        radius: 26,
                        backgroundColor: AppTheme.accent.withAlpha(40),
                        child: const Icon(Icons.person, color: AppTheme.accent, size: 30),
                      ),
                      const SizedBox(width: 14),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              authState.account?.username ?? 'Guest User',
                              style: const TextStyle(
                                fontSize: 18,
                                fontWeight: FontWeight.bold,
                                color: AppTheme.textPrimary,
                              ),
                            ),
                            const SizedBox(height: 4),
                            Container(
                              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
                              decoration: BoxDecoration(
                                color: AppTheme.surfaceLight,
                                borderRadius: BorderRadius.circular(4),
                              ),
                              child: Text(
                                authState.account?.role.toJson() ?? 'Standard',
                                style: const TextStyle(
                                  color: AppTheme.accent,
                                  fontSize: 11,
                                  fontWeight: FontWeight.bold,
                                ),
                              ),
                            ),
                          ],
                        ),
                      ),
                      ElevatedButton(
                        onPressed: () => showServerConnectDialog(
                          context,
                          accentColor: AppTheme.accent,
                        ),
                        child: Text(authState.isAuthenticated ? 'Hub' : 'Sign In'),
                      ),
                    ],
                  ),
                  const SizedBox(height: 10),
                  InkWell(
                    onTap: () => showServerConnectDialog(
                      context,
                      accentColor: AppTheme.accent,
                    ),
                    borderRadius: BorderRadius.circular(6),
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
                      decoration: BoxDecoration(
                        color: AppTheme.surfaceLight.withAlpha(140),
                        borderRadius: BorderRadius.circular(6),
                      ),
                      child: Row(
                        children: [
                          Icon(
                            Icons.language,
                            size: 15,
                            color: connState.isReachable == true
                                ? Colors.greenAccent
                                : AppTheme.accent,
                          ),
                          const SizedBox(width: 8),
                          Expanded(
                            child: Text(
                              'Hub Domain: ${connState.serverUrl}',
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: const TextStyle(
                                fontSize: 12,
                                color: AppTheme.textSecondary,
                              ),
                            ),
                          ),
                          const Text(
                            'Edit',
                            style: TextStyle(
                              fontSize: 12,
                              fontWeight: FontWeight.bold,
                              color: AppTheme.accent,
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 16),

          // Profiles Section
          const Text(
            'Profiles',
            style: TextStyle(
              fontSize: 16,
              fontWeight: FontWeight.bold,
              color: AppTheme.textPrimary,
            ),
          ),
          const SizedBox(height: 12),

          if (authState.account?.profiles.isEmpty ?? true)
            const Text('No profiles available', style: TextStyle(color: AppTheme.textMuted))
          else
            ...authState.account!.profiles.map((profile) {
              final isActive = authState.activeProfile?.id == profile.id;
              return Card(
                margin: const EdgeInsets.only(bottom: 8),
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(10),
                  side: BorderSide(
                    color: isActive ? AppTheme.accent : AppTheme.surfaceLight,
                    width: isActive ? 1.5 : 1,
                  ),
                ),
                child: ListTile(
                  leading: CircleAvatar(
                    radius: 18,
                    backgroundColor: isActive ? AppTheme.accent : AppTheme.surfaceLight,
                    child: Text(
                      profile.name.substring(0, 1).toUpperCase(),
                      style: TextStyle(
                        color: isActive ? Colors.black : AppTheme.textPrimary,
                        fontWeight: FontWeight.bold,
                      ),
                    ),
                  ),
                  title: Text(
                    profile.name,
                    style: const TextStyle(
                      fontWeight: FontWeight.w600,
                      color: AppTheme.textPrimary,
                    ),
                  ),
                  subtitle: Text(
                    profile.isKids ? 'Kids Profile (Max Rating: ${profile.maxAgeRating})' : 'Standard Profile',
                    style: const TextStyle(color: AppTheme.textMuted, fontSize: 12),
                  ),
                  trailing: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      if (profile.hasPin)
                        const Icon(Icons.lock, size: 16, color: AppTheme.accentPurple),
                      const SizedBox(width: 8),
                      if (isActive)
                        const Icon(Icons.check_circle, color: AppTheme.accent, size: 20)
                      else
                        OutlinedButton(
                          onPressed: () {
                            ref
                                .read(authNotifierProvider.notifier)
                                .switchProfile(profile.id);
                          },
                          style: OutlinedButton.styleFrom(
                            visualDensity: VisualDensity.compact,
                            foregroundColor: AppTheme.textPrimary,
                            side: const BorderSide(color: AppTheme.surfaceLight),
                          ),
                          child: const Text('Switch', style: TextStyle(fontSize: 12)),
                        ),
                    ],
                  ),
                ),
              );
            }),

          const SizedBox(height: 24),

          // Hub Connection & Platform Shortcuts
          const Text(
            'Hub Access & Quick Actions',
            style: TextStyle(
              fontSize: 16,
              fontWeight: FontWeight.bold,
              color: AppTheme.textPrimary,
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: Column(
              children: [
                ListTile(
                  leading: const Icon(Icons.sync, color: AppTheme.accent),
                  title: const Text('Sync Library & Roots', style: TextStyle(fontSize: 14, fontWeight: FontWeight.w600)),
                  subtitle: const Text('Refresh media catalog and enrolled storage', style: TextStyle(fontSize: 12, color: AppTheme.textMuted)),
                  onTap: () {
                    ref.read(mediaNotifierProvider.notifier).loadAll();
                    ref.read(storageNotifierProvider.notifier).loadRoots();
                  },
                ),
                const Divider(height: 1, color: AppTheme.surfaceLight),
                const ListTile(
                  leading: Icon(Icons.public, color: AppTheme.accentPurple),
                  title: Text('Remote Access Modes', style: TextStyle(fontSize: 14, fontWeight: FontWeight.w600)),
                  subtitle: Text('LAN (0.0.0.0:8080) • Tailscale VPN • Reverse Proxy • Relay', style: TextStyle(fontSize: 12, color: AppTheme.textMuted)),
                ),
              ],
            ),
          ),

          const SizedBox(height: 24),

          // Background Photo Auto-Backup
          const Text(
            'Camera Roll Auto-Backup',
            style: TextStyle(
              fontSize: 16,
              fontWeight: FontWeight.bold,
              color: AppTheme.textPrimary,
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: Column(
              children: [
                SwitchListTile(
                  secondary: const Icon(Icons.photo_library_outlined, color: AppTheme.accent),
                  title: const Text('Background Photo Auto-Backup'),
                  subtitle: Text(
                    '${backupState.statusMessage} • Uploaded: ${backupState.uploadedCount} • Deduped: ${backupState.deduplicatedCount} • Queued: ${backupState.queuedCount}',
                    style: const TextStyle(color: AppTheme.textMuted, fontSize: 12),
                  ),
                  value: backupState.enabled,
                  activeThumbColor: AppTheme.accent,
                  onChanged: (val) => ref.read(photoBackupProvider.notifier).setEnabled(val),
                ),
                const Divider(height: 1, color: AppTheme.surfaceLight),
                SwitchListTile(
                  secondary: const Icon(Icons.wifi, color: AppTheme.accentPurple),
                  title: const Text('Upload on Wi-Fi Only'),
                  subtitle: Text(
                    backupState.backgroundTaskScheduled
                        ? 'WorkManager / BGTaskScheduler armed (Root: ${backupState.targetRootId})'
                        : 'Incremental BLAKE3 deduplication enabled',
                    style: const TextStyle(color: AppTheme.textMuted, fontSize: 11),
                  ),
                  value: backupState.wifiOnly,
                  activeThumbColor: AppTheme.accent,
                  onChanged: backupState.enabled
                      ? (val) => ref.read(photoBackupProvider.notifier).setWifiOnly(val)
                      : null,
                ),
                if (backupState.enabled) ...[
                  const Divider(height: 1, color: AppTheme.surfaceLight),
                  ListTile(
                    leading: const Icon(Icons.cloud_upload_outlined, color: AppTheme.accent),
                    title: const Text('Back Up Camera Roll Now'),
                    subtitle: Text(
                      '${backupState.knownBlake3Hashes.length} BLAKE3 digest(s) indexed',
                      style: const TextStyle(color: AppTheme.textMuted, fontSize: 11),
                    ),
                    trailing: backupState.isSyncing
                        ? const SizedBox(
                            width: 18,
                            height: 18,
                            child: CircularProgressIndicator(strokeWidth: 2),
                          )
                        : const Icon(Icons.chevron_right),
                    onTap: backupState.isSyncing
                        ? null
                        : () => ref.read(photoBackupProvider.notifier).runBackupNow(),
                  ),
                  const Divider(height: 1, color: AppTheme.surfaceLight),
                  ListTile(
                    leading: const Icon(Icons.schedule_send_outlined, color: AppTheme.accentPurple),
                    title: const Text('Queue OS Background Sync'),
                    subtitle: const Text(
                      'Triggers Android WorkManager / iOS BGTaskScheduler job',
                      style: TextStyle(color: AppTheme.textMuted, fontSize: 11),
                    ),
                    onTap: () => ref
                        .read(photoBackupProvider.notifier)
                        .scheduleImmediateBackgroundRun(),
                  ),
                ],
              ],
            ),
          ),

          const SizedBox(height: 24),

          // Offline Mode & Encrypted Downloads Manager
          const Text(
            'Offline Cache & Downloads',
            style: TextStyle(
              fontSize: 16,
              fontWeight: FontWeight.bold,
              color: AppTheme.textPrimary,
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: Column(
              children: [
                SwitchListTile(
                  secondary: const Icon(Icons.airplanemode_active, color: AppTheme.accent),
                  title: const Text('Offline Mode'),
                  subtitle: Text(
                    '${offlineState.completedDownloadsCount} downloaded • '
                    '${offlineState.pendingWatchCount} bookmark(s) queued',
                    style: const TextStyle(color: AppTheme.textMuted, fontSize: 12),
                  ),
                  value: offlineState.isOffline,
                  activeThumbColor: AppTheme.accent,
                  onChanged: (val) =>
                      ref.read(offlineModeProvider.notifier).setOfflineMode(val),
                ),
                const Divider(height: 1, color: AppTheme.surfaceLight),
                ListTile(
                  leading: const Icon(Icons.sd_storage_outlined, color: AppTheme.accentPurple),
                  title: const Text('Offline Storage Cap'),
                  subtitle: Text(
                    'Cap: ${(offlineState.storageCapBytes / (1024 * 1024 * 1024)).toStringAsFixed(0)} GB',
                    style: const TextStyle(color: AppTheme.textMuted, fontSize: 12),
                  ),
                  trailing: PopupMenuButton<int>(
                    color: AppTheme.surface,
                    onSelected: (gb) => ref
                        .read(offlineModeProvider.notifier)
                        .setStorageCapBytes(gb * 1024 * 1024 * 1024),
                    itemBuilder: (_) => const [
                      PopupMenuItem(value: 1, child: Text('1 GB')),
                      PopupMenuItem(value: 4, child: Text('4 GB')),
                      PopupMenuItem(value: 16, child: Text('16 GB')),
                    ],
                    child: Chip(
                      backgroundColor: AppTheme.surfaceLight,
                      label: Text(
                        '${(offlineState.storageCapBytes / (1024 * 1024 * 1024)).toStringAsFixed(0)} GB',
                        style: const TextStyle(fontSize: 11),
                      ),
                    ),
                  ),
                ),
                ...offlineState.downloads.map((dl) {
                  return ListTile(
                    title: Text(dl.title, maxLines: 1, overflow: TextOverflow.ellipsis),
                    subtitle: Text(
                      '${dl.status.name} • ${(dl.progressRatio * 100).round()}% • ChaCha20-Poly1305',
                      style: const TextStyle(fontSize: 11, color: AppTheme.textMuted),
                    ),
                    trailing: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        if (dl.status == DownloadStatus.downloading)
                          IconButton(
                            tooltip: 'Pause Download',
                            icon: const Icon(Icons.pause, size: 18),
                            onPressed: () =>
                                ref.read(offlineModeProvider.notifier).pauseDownload(dl.mediaId),
                          )
                        else if (dl.status == DownloadStatus.paused ||
                            dl.status == DownloadStatus.failed)
                          IconButton(
                            tooltip: 'Resume Download',
                            icon: const Icon(Icons.play_arrow, size: 18),
                            onPressed: () =>
                                ref.read(offlineModeProvider.notifier).resumeDownload(dl.mediaId),
                          ),
                        IconButton(
                          tooltip: 'Delete Offline File',
                          icon: const Icon(Icons.delete_outline, size: 18, color: AppTheme.danger),
                          onPressed: () =>
                              ref.read(offlineModeProvider.notifier).deleteDownload(dl.mediaId),
                        ),
                      ],
                    ),
                  );
                }),
              ],
            ),
          ),

          const SizedBox(height: 24),

          // Logout Button
          ElevatedButton.icon(
            onPressed: () => ref.read(authNotifierProvider.notifier).logout(),
            style: ElevatedButton.styleFrom(
              backgroundColor: AppTheme.surfaceLight,
              foregroundColor: AppTheme.danger,
              padding: const EdgeInsets.symmetric(vertical: 14),
              shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
            ),
            icon: const Icon(Icons.logout, size: 18),
            label: const Text('Log Out', style: TextStyle(fontWeight: FontWeight.bold)),
          ),
        ],
      ),
    );
  }
}
