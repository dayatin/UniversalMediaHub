import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/desktop_theme.dart';

class DesktopStorageView extends ConsumerWidget {
  const DesktopStorageView({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final storageState = ref.watch(storageNotifierProvider);

    return Scaffold(
      backgroundColor: DesktopTheme.background,
      body: Column(
        children: [
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
            color: DesktopTheme.surface,
            child: Row(
              children: [
                const Text(
                  'Storage Studio',
                  style: TextStyle(
                    fontSize: 20,
                    fontWeight: FontWeight.bold,
                    color: DesktopTheme.textPrimary,
                  ),
                ),
                const Spacer(),
                IconButton(
                  icon: const Icon(Icons.refresh, size: 20),
                  onPressed: () => ref.read(storageNotifierProvider.notifier).loadRoots(),
                  tooltip: 'Refresh Storage',
                ),
              ],
            ),
          ),
          Expanded(
            child: storageState.isLoading
                ? const Center(child: CircularProgressIndicator(color: DesktopTheme.accent))
                : ListView(
                    padding: const EdgeInsets.all(20),
                    children: [
                      const UmhDeviceMeshPanel(
                        accentColor: DesktopTheme.accent,
                        surfaceColor: DesktopTheme.surface,
                      ),
                      const SizedBox(height: 16),
                      if (storageState.telemetry != null) ...[
                        _CapacityMetricsRow(telemetry: storageState.telemetry!),
                        const SizedBox(height: 24),
                      ],
                      const Text(
                        'Enrolled Storage Roots',
                        style: TextStyle(
                          fontSize: 16,
                          fontWeight: FontWeight.bold,
                          color: DesktopTheme.textPrimary,
                        ),
                      ),
                      const SizedBox(height: 12),
                      ...storageState.roots.map((root) {
                        final probe = storageState.probeResults[root.id];
                        return _RootRowCard(
                          root: root,
                          probeResult: probe,
                          onProbe: () =>
                              ref.read(storageNotifierProvider.notifier).probeRoot(root.id),
                        );
                      }),
                    ],
                  ),
          ),
        ],
      ),
    );
  }
}

class _CapacityMetricsRow extends StatelessWidget {
  final StorageTelemetry telemetry;

  const _CapacityMetricsRow({required this.telemetry});

  @override
  Widget build(BuildContext context) {
    final usedRatio = telemetry.totalStorageBytes > 0
        ? (telemetry.usedStorageBytes / telemetry.totalStorageBytes).clamp(0.0, 1.0)
        : 0.0;

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(20.0),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                const Icon(Icons.pie_chart, color: DesktopTheme.accent, size: 22),
                const SizedBox(width: 10),
                const Text(
                  'Cluster Capacity & Allocation',
                  style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold),
                ),
                const Spacer(),
                Text(
                  '${(usedRatio * 100).toStringAsFixed(1)}% Allocated',
                  style: const TextStyle(
                    color: DesktopTheme.accent,
                    fontWeight: FontWeight.bold,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 16),
            ClipRRect(
              borderRadius: BorderRadius.circular(4),
              child: LinearProgressIndicator(
                value: usedRatio,
                minHeight: 10,
                backgroundColor: DesktopTheme.surfaceLight,
                color: DesktopTheme.accent,
              ),
            ),
            const SizedBox(height: 16),
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Text('Total: ${_formatBytes(telemetry.totalStorageBytes)}',
                    style: const TextStyle(color: DesktopTheme.textSecondary, fontSize: 13)),
                Text('Used: ${_formatBytes(telemetry.usedStorageBytes)}',
                    style: const TextStyle(color: DesktopTheme.textSecondary, fontSize: 13)),
                Text('Free: ${_formatBytes(telemetry.freeStorageBytes)}',
                    style: const TextStyle(color: DesktopTheme.textSecondary, fontSize: 13)),
                Text('Active Roots: ${telemetry.activeRootsCount}',
                    style: const TextStyle(color: DesktopTheme.success, fontSize: 13)),
              ],
            ),
          ],
        ),
      ),
    );
  }

  String _formatBytes(int bytes) {
    return '${(bytes / (1024 * 1024 * 1024)).toStringAsFixed(2)} GB';
  }
}

class _RootRowCard extends StatelessWidget {
  final StorageRoot root;
  final RootProbeResult? probeResult;
  final VoidCallback onProbe;

  const _RootRowCard({
    required this.root,
    this.probeResult,
    required this.onProbe,
  });

  @override
  Widget build(BuildContext context) {
    Color stateColor;
    switch (root.state) {
      case StorageLifecycleState.active:
        stateColor = DesktopTheme.success;
        break;
      case StorageLifecycleState.degraded:
      case StorageLifecycleState.suspended:
        stateColor = DesktopTheme.warning;
        break;
      case StorageLifecycleState.offline:
      case StorageLifecycleState.revoked:
      case StorageLifecycleState.readOnlyLocked:
        stateColor = DesktopTheme.danger;
        break;
      case StorageLifecycleState.syncing:
        stateColor = DesktopTheme.accent;
        break;
    }

    return Card(
      margin: const EdgeInsets.only(bottom: 12),
      child: Padding(
        padding: const EdgeInsets.all(16.0),
        child: Row(
          children: [
            Container(
              width: 10,
              height: 10,
              decoration: BoxDecoration(color: stateColor, shape: BoxShape.circle),
            ),
            const SizedBox(width: 12),
            Expanded(
              flex: 3,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    root.name,
                    style: const TextStyle(fontWeight: FontWeight.bold, fontSize: 14),
                  ),
                  const SizedBox(height: 2),
                  Text(
                    root.path,
                    style: const TextStyle(
                      fontFamily: 'monospace',
                      fontSize: 11,
                      color: DesktopTheme.textMuted,
                    ),
                  ),
                ],
              ),
            ),
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
              decoration: BoxDecoration(
                color: stateColor.withAlpha(30),
                borderRadius: BorderRadius.circular(4),
                border: Border.all(color: stateColor.withAlpha(100)),
              ),
              child: Text(
                root.state.toJson(),
                style: TextStyle(color: stateColor, fontSize: 11, fontWeight: FontWeight.bold),
              ),
            ),
            const SizedBox(width: 24),
            Expanded(
              flex: 2,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  LinearProgressIndicator(
                    value: root.usedPercentage,
                    backgroundColor: DesktopTheme.surfaceLight,
                    color: DesktopTheme.accent,
                    minHeight: 4,
                  ),
                  const SizedBox(height: 4),
                  Text(
                    '${(root.usedPercentage * 100).toStringAsFixed(1)}% Used',
                    style: const TextStyle(fontSize: 10, color: DesktopTheme.textMuted),
                  ),
                ],
              ),
            ),
            const SizedBox(width: 24),
            if (probeResult != null)
              Text(
                '${probeResult!.latencyMs}ms',
                style: const TextStyle(color: DesktopTheme.textSecondary, fontSize: 12),
              ),
            const SizedBox(width: 12),
            OutlinedButton(
              onPressed: onProbe,
              style: OutlinedButton.styleFrom(
                visualDensity: VisualDensity.compact,
                side: const BorderSide(color: DesktopTheme.surfaceLight),
              ),
              child: const Text('Probe', style: TextStyle(fontSize: 12)),
            ),
          ],
        ),
      ),
    );
  }
}
