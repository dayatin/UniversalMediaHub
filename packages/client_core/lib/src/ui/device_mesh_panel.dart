import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../models/storage.dart';
import '../providers/providers.dart';
import 'server_connect_dialog.dart';

/// Shared Device Mesh & Transfer Center summary card for Desktop, Mobile, and 10-foot Android TV.
///
/// Honors platform UX contracts:
/// - Desktop/Mobile: Shows active mesh endpoint, transport cascade, online/offline storage source
///   counts, unified transfer history count, Connect/QR Pair button, and Add Folder picker.
/// - Android TV (`isTvMode: true`): Enlarges typography, hides desktop file pickers, and uses
///   explicit focusable buttons safe for D-pad navigation.
class UmhDeviceMeshPanel extends ConsumerWidget {
  final Color accentColor;
  final Color surfaceColor;
  final bool isTvMode;
  final ValueChanged<String>? onFolderSelected;

  const UmhDeviceMeshPanel({
    super.key,
    required this.accentColor,
    required this.surfaceColor,
    this.isTvMode = false,
    this.onFolderSelected,
  });

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final conn = ref.watch(serverConnectionProvider);
    final storage = ref.watch(storageNotifierProvider);
    final transferEngine = ref.watch(unifiedTransferEngineProvider);
    final offline = ref.watch(offlineModeProvider);

    final onlineRoots =
        storage.roots.where((r) => r.state == StorageLifecycleState.active).length;
    final offlineRoots = storage.roots.length - onlineRoots;
    final transferHistoryCount = transferEngine.history.length;
    final activeTransfers = transferEngine.queue.activeTransfers.length;

    return Container(
      padding: EdgeInsets.all(isTvMode ? 20 : 14),
      decoration: BoxDecoration(
        color: surfaceColor,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: accentColor.withAlpha(80)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              Icon(Icons.hub_outlined, color: accentColor, size: isTvMode ? 26 : 20),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  'Universal Device Mesh',
                  style: TextStyle(
                    fontSize: isTvMode ? 18 : 15,
                    fontWeight: FontWeight.bold,
                    color: Colors.white,
                  ),
                ),
              ),
              Container(
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
                decoration: BoxDecoration(
                  color: (offline.isOffline ? Colors.amber : Colors.green).withAlpha(40),
                  borderRadius: BorderRadius.circular(999),
                ),
                child: Text(
                  offline.isOffline ? 'OFFLINE' : 'DIRECT-FIRST',
                  style: TextStyle(
                    fontSize: isTvMode ? 12 : 10,
                    fontWeight: FontWeight.w700,
                    color: offline.isOffline ? Colors.amber : Colors.greenAccent,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 8),
          Text(
            'Endpoint: ${conn.displayHost}  •  Cascade: LAN → Overlay → P2P → E2EE Relay',
            style: TextStyle(
              fontSize: isTvMode ? 14 : 12,
              color: Colors.white70,
            ),
          ),
          const SizedBox(height: 10),
          Wrap(
            spacing: 12,
            runSpacing: 8,
            children: [
              _MetricPill(
                label: 'Sources Online',
                value: '$onlineRoots / ${storage.roots.length}',
                accentColor: accentColor,
                isTvMode: isTvMode,
              ),
              if (offlineRoots > 0)
                _MetricPill(
                  label: 'Offline Sources',
                  value: '$offlineRoots',
                  accentColor: Colors.amber,
                  isTvMode: isTvMode,
                ),
              _MetricPill(
                label: 'Transfers',
                value: '$activeTransfers active • $transferHistoryCount history',
                accentColor: accentColor,
                isTvMode: isTvMode,
              ),
            ],
          ),
          const SizedBox(height: 12),
          Wrap(
            spacing: 10,
            runSpacing: 8,
            children: [
              ElevatedButton.icon(
                onPressed: () => showServerConnectDialog(
                  context,
                  accentColor: accentColor,
                ),
                style: ElevatedButton.styleFrom(
                  backgroundColor: accentColor,
                  foregroundColor: Colors.black,
                ),
                icon: const Icon(Icons.qr_code_scanner, size: 18),
                label: const Text('Pair / Connect Hub'),
              ),
              if (!isTvMode)
                OutlinedButton.icon(
                  onPressed: () async {
                    final dir = await ref.read(osFilePickerProvider).pickDirectory();
                    if (dir != null && dir.isNotEmpty) {
                      onFolderSelected?.call(dir);
                      if (context.mounted) {
                        ScaffoldMessenger.of(context).showSnackBar(
                          SnackBar(content: Text('Selected folder: $dir')),
                        );
                      }
                    }
                  },
                  icon: const Icon(Icons.create_new_folder_outlined, size: 18),
                  label: const Text('Add Folder / Drive'),
                ),
            ],
          ),
        ],
      ),
    );
  }
}

class _MetricPill extends StatelessWidget {
  final String label;
  final String value;
  final Color accentColor;
  final bool isTvMode;

  const _MetricPill({
    required this.label,
    required this.value,
    required this.accentColor,
    required this.isTvMode,
  });

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: EdgeInsets.symmetric(
        horizontal: isTvMode ? 12 : 10,
        vertical: isTvMode ? 6 : 4,
      ),
      decoration: BoxDecoration(
        color: Colors.white.withAlpha(15),
        borderRadius: BorderRadius.circular(8),
      ),
      child: Text(
        '$label: $value',
        style: TextStyle(
          fontSize: isTvMode ? 13 : 11,
          color: Colors.white,
          fontWeight: FontWeight.w500,
        ),
      ),
    );
  }
}
