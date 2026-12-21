import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/app_theme.dart';

class StorageScreen extends ConsumerWidget {
  const StorageScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final storageState = ref.watch(storageNotifierProvider);

    return Scaffold(
      appBar: AppBar(
        title: const Text('Storage Studio'),
        actions: [
          IconButton(
            icon: const Icon(Icons.refresh),
            onPressed: () => ref.read(storageNotifierProvider.notifier).loadRoots(),
          ),
        ],
      ),
      body: storageState.isLoading
          ? const Center(child: CircularProgressIndicator(color: AppTheme.accent))
          : RefreshIndicator(
              color: AppTheme.accent,
              onRefresh: () => ref.read(storageNotifierProvider.notifier).loadRoots(),
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  const UmhDeviceMeshPanel(
                    accentColor: AppTheme.accent,
                    surfaceColor: AppTheme.surface,
                  ),
                  const SizedBox(height: 16),
                  // Global Capacity Card
                  if (storageState.telemetry != null) ...[
                    _TelemetryCard(telemetry: storageState.telemetry!),
                    const SizedBox(height: 20),
                  ],

                  const Text(
                    'Storage Roots',
                    style: TextStyle(
                      fontSize: 18,
                      fontWeight: FontWeight.bold,
                      color: AppTheme.textPrimary,
                    ),
                  ),
                  const SizedBox(height: 12),

                  if (storageState.roots.isEmpty)
                    const Padding(
                      padding: EdgeInsets.symmetric(vertical: 40),
                      child: Center(
                        child: Text(
                          'No storage roots enrolled',
                          style: TextStyle(color: AppTheme.textMuted),
                        ),
                      ),
                    )
                  else
                    ...storageState.roots.map((root) {
                      final probe = storageState.probeResults[root.id];
                      return _StorageRootCard(
                        root: root,
                        probeResult: probe,
                        onProbe: () =>
                            ref.read(storageNotifierProvider.notifier).probeRoot(root.id),
                      );
                    }),
                ],
              ),
            ),
    );
  }
}

class _TelemetryCard extends StatelessWidget {
  final StorageTelemetry telemetry;

  const _TelemetryCard({required this.telemetry});

  @override
  Widget build(BuildContext context) {
    final usedRatio = telemetry.totalStorageBytes > 0
        ? (telemetry.usedStorageBytes / telemetry.totalStorageBytes).clamp(0.0, 1.0)
        : 0.0;

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16.0),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                const Icon(Icons.pie_chart, color: AppTheme.accent, size: 20),
                const SizedBox(width: 8),
                const Text(
                  'Cluster Capacity',
                  style: TextStyle(
                    fontSize: 16,
                    fontWeight: FontWeight.bold,
                    color: AppTheme.textPrimary,
                  ),
                ),
                const Spacer(),
                Text(
                  '${(usedRatio * 100).toStringAsFixed(1)}% Used',
                  style: const TextStyle(
                    color: AppTheme.accent,
                    fontWeight: FontWeight.bold,
                    fontSize: 13,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 12),
            ClipRRect(
              borderRadius: BorderRadius.circular(4),
              child: LinearProgressIndicator(
                value: usedRatio,
                minHeight: 8,
                backgroundColor: AppTheme.surfaceLight,
                color: usedRatio > 0.9 ? AppTheme.danger : AppTheme.accent,
              ),
            ),
            const SizedBox(height: 12),
            Wrap(
              spacing: 16,
              runSpacing: 4,
              alignment: WrapAlignment.spaceBetween,
              children: [
                Text(
                  'Used: ${_formatBytes(telemetry.usedStorageBytes)}',
                  style: const TextStyle(color: AppTheme.textSecondary, fontSize: 12),
                ),
                Text(
                  'Free: ${_formatBytes(telemetry.freeStorageBytes)}',
                  style: const TextStyle(color: AppTheme.textSecondary, fontSize: 12),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  String _formatBytes(int bytes) {
    if (bytes < 1024 * 1024 * 1024) {
      return '${(bytes / (1024 * 1024)).toStringAsFixed(1)} MB';
    }
    return '${(bytes / (1024 * 1024 * 1024)).toStringAsFixed(2)} GB';
  }
}

class _StorageRootCard extends StatelessWidget {
  final StorageRoot root;
  final RootProbeResult? probeResult;
  final VoidCallback onProbe;

  const _StorageRootCard({
    required this.root,
    this.probeResult,
    required this.onProbe,
  });

  @override
  Widget build(BuildContext context) {
    Color stateColor;
    switch (root.state) {
      case StorageLifecycleState.active:
        stateColor = AppTheme.success;
        break;
      case StorageLifecycleState.degraded:
      case StorageLifecycleState.suspended:
        stateColor = AppTheme.warning;
        break;
      case StorageLifecycleState.offline:
      case StorageLifecycleState.revoked:
      case StorageLifecycleState.readOnlyLocked:
        stateColor = AppTheme.danger;
        break;
      case StorageLifecycleState.syncing:
        stateColor = AppTheme.accent;
        break;
    }

    return Card(
      margin: const EdgeInsets.only(bottom: 12),
      child: Padding(
        padding: const EdgeInsets.all(16.0),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Container(
                  width: 10,
                  height: 10,
                  decoration: BoxDecoration(
                    color: stateColor,
                    shape: BoxShape.circle,
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    root.name,
                    style: const TextStyle(
                      fontWeight: FontWeight.bold,
                      fontSize: 15,
                      color: AppTheme.textPrimary,
                    ),
                  ),
                ),
                Container(
                  padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
                  decoration: BoxDecoration(
                    color: stateColor.withAlpha(40),
                    borderRadius: BorderRadius.circular(6),
                    border: Border.all(color: stateColor.withAlpha(120)),
                  ),
                  child: Text(
                    root.state.toJson(),
                    style: TextStyle(color: stateColor, fontSize: 11, fontWeight: FontWeight.bold),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 6),
            Text(
              root.path,
              style: const TextStyle(
                fontFamily: 'monospace',
                fontSize: 12,
                color: AppTheme.textMuted,
              ),
            ),
            const SizedBox(height: 10),
            ClipRRect(
              borderRadius: BorderRadius.circular(3),
              child: LinearProgressIndicator(
                value: root.usedPercentage,
                minHeight: 5,
                backgroundColor: AppTheme.surfaceLight,
                color: AppTheme.accent,
              ),
            ),
            const SizedBox(height: 10),
            Row(
              children: [
                if (root.isEncrypted) ...[
                  const Icon(Icons.lock, size: 14, color: AppTheme.accent),
                  const SizedBox(width: 4),
                  const Text('Encrypted', style: TextStyle(color: AppTheme.textSecondary, fontSize: 11)),
                  const SizedBox(width: 12),
                ],
                if (probeResult != null)
                  Text(
                    'Probe: ${probeResult!.latencyMs}ms',
                    style: const TextStyle(color: AppTheme.textSecondary, fontSize: 11),
                  ),
                const Spacer(),
                OutlinedButton.icon(
                  onPressed: onProbe,
                  style: OutlinedButton.styleFrom(
                    visualDensity: VisualDensity.compact,
                    foregroundColor: AppTheme.accent,
                    side: const BorderSide(color: AppTheme.surfaceLight),
                  ),
                  icon: const Icon(Icons.network_ping, size: 14),
                  label: const Text('Probe', style: TextStyle(fontSize: 12)),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
