import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/desktop_theme.dart';

class DesktopSettingsView extends ConsumerStatefulWidget {
  const DesktopSettingsView({super.key});

  @override
  ConsumerState<DesktopSettingsView> createState() => _DesktopSettingsViewState();
}

class _DesktopSettingsViewState extends ConsumerState<DesktopSettingsView> {
  final TextEditingController _urlController = TextEditingController();
  List<ConnectionCandidate> _probedCandidates = [];
  bool _isProbing = false;
  String? _saveStatus;

  @override
  void initState() {
    super.initState();
    _urlController.text = ref.read(serverConnectionProvider).serverUrl;
  }

  @override
  void dispose() {
    _urlController.dispose();
    super.dispose();
  }

  Future<void> _saveDomainAndConnect() async {
    setState(() {
      _isProbing = true;
      _saveStatus = null;
    });
    final ok = await ref
        .read(serverConnectionProvider.notifier)
        .saveServerUrl(_urlController.text);
    final conn = ref.read(serverConnectionProvider);
    if (!mounted) return;
    _urlController.text = conn.serverUrl;
    if (ok) {
      ref.read(authNotifierProvider.notifier).initialize();
      ref.read(mediaNotifierProvider.notifier).loadAll();
      ref.read(storageNotifierProvider.notifier).loadRoots();
      await ref.read(offlineModeProvider.notifier).setOfflineMode(false);
    }
    if (!mounted) return;
    setState(() {
      _isProbing = false;
      _saveStatus = conn.errorMessage ?? conn.statusMessage;
    });
  }

  Future<void> _runHappyEyeballsProbe() async {
    setState(() {
      _isProbing = true;
    });

    final prober = HappyEyeballsProber();
    String normalizedUrl;
    try {
      normalizedUrl = normalizeServerUrl(_urlController.text);
    } on FormatException catch (e) {
      setState(() {
        _isProbing = false;
        _saveStatus = e.message;
      });
      return;
    }

    final enteredUri = Uri.parse(normalizedUrl);
    final isLocalOrLan = enteredUri.host == '127.0.0.1' ||
        enteredUri.host == 'localhost' ||
        enteredUri.host.startsWith('192.168.') ||
        enteredUri.host.startsWith('10.');

    final candidates = [
      ConnectionCandidate(
        tier: isLocalOrLan ? ConnectionTier.directLan : ConnectionTier.directRemote,
        uri: enteredUri,
      ),
      if (isLocalOrLan)
        ConnectionCandidate(
          tier: ConnectionTier.meshOverlay,
          uri: Uri.parse('http://100.64.0.1:8080'),
        ),
    ];

    final results = <ConnectionCandidate>[];
    for (final c in candidates) {
      final res = await prober.probeCandidate(c);
      results.add(res);
    }

    setState(() {
      _probedCandidates = results;
      _isProbing = false;
    });
  }

  Future<void> _showAddFolderPairDialog() async {
    final localCtrl = TextEditingController();
    final remoteVfsCtrl = TextEditingController(text: '/');
    final storageState = ref.read(storageNotifierProvider);
    var selectedRootId =
        storageState.roots.isNotEmpty ? storageState.roots.first.id : 'default';

    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDialogState) => AlertDialog(
          backgroundColor: DesktopTheme.surface,
          title: const Text('Add BLAKE3 Folder Sync Pair'),
          content: SizedBox(
            width: 440,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Row(
                  children: [
                    Expanded(
                      child: TextField(
                        controller: localCtrl,
                        style: const TextStyle(fontSize: 13, fontFamily: 'monospace'),
                        decoration: InputDecoration(
                          labelText: 'Local Folder Path',
                          hintText: r'C:\Users\you\Documents\UMH-Sync',
                          filled: true,
                          fillColor: DesktopTheme.surfaceLight,
                          border: OutlineInputBorder(borderRadius: BorderRadius.circular(6)),
                        ),
                      ),
                    ),
                    const SizedBox(width: 8),
                    OutlinedButton.icon(
                      icon: const Icon(Icons.folder_open, size: 16),
                      label: const Text('Browse...'),
                      onPressed: () async {
                        final dir = await ref.read(osFilePickerProvider).pickDirectory();
                        if (dir != null && dir.isNotEmpty) {
                          setDialogState(() {
                            localCtrl.text = dir;
                          });
                        }
                      },
                    ),
                  ],
                ),
                const SizedBox(height: 12),
                TextFormField(
                  initialValue: selectedRootId,
                  onChanged: (v) => setDialogState(() => selectedRootId = v),
                  style: const TextStyle(fontSize: 13, fontFamily: 'monospace'),
                  decoration: InputDecoration(
                    labelText: 'Remote Hub Storage Root ID',
                    filled: true,
                    fillColor: DesktopTheme.surfaceLight,
                    border: OutlineInputBorder(borderRadius: BorderRadius.circular(6)),
                  ),
                ),
                const SizedBox(height: 12),
                TextField(
                  controller: remoteVfsCtrl,
                  style: const TextStyle(fontSize: 13, fontFamily: 'monospace'),
                  decoration: InputDecoration(
                    labelText: 'Remote Folder Prefix',
                    hintText: '/Work',
                    filled: true,
                    fillColor: DesktopTheme.surfaceLight,
                    border: OutlineInputBorder(borderRadius: BorderRadius.circular(6)),
                  ),
                ),
                const SizedBox(height: 8),
                const Text(
                  'Conflicting or replaced files are safely snapshotted in .umh-versions before overwriting.',
                  style: TextStyle(fontSize: 11, color: DesktopTheme.textMuted),
                ),
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(),
              child: const Text('Cancel'),
            ),
            ElevatedButton(
              onPressed: () {
                final localPath = localCtrl.text.trim();
                final rootId = selectedRootId.trim();
                if (localPath.isNotEmpty && rootId.isNotEmpty) {
                  ref.read(folderSyncProvider.notifier).addFolderPair(
                        localDirectoryPath: localPath,
                        remoteRootId: rootId,
                        remoteVirtualPath: remoteVfsCtrl.text.trim(),
                      );
                }
                Navigator.of(ctx).pop();
              },
              style: ElevatedButton.styleFrom(
                backgroundColor: DesktopTheme.accent,
                foregroundColor: Colors.black,
              ),
              child: const Text('Add Sync Pair'),
            ),
          ],
        ),
      ),
    );
    localCtrl.dispose();
    remoteVfsCtrl.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final authState = ref.watch(authNotifierProvider);
    final windowState = ref.watch(desktopWindowTrayProvider);
    final offlineState = ref.watch(offlineModeProvider);
    final syncState = ref.watch(folderSyncProvider);

    return Scaffold(
      backgroundColor: DesktopTheme.background,
      body: ListView(
        padding: const EdgeInsets.all(24),
        children: [
          const Text(
            'Settings & Network Diagnostics',
            style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold),
          ),
          const SizedBox(height: 20),

          // Server Endpoint Card
          Card(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Text(
                    'Server Endpoint & Prober',
                    style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold),
                  ),
                  const SizedBox(height: 12),
                  Row(
                    children: [
                      Expanded(
                        child: TextField(
                          controller: _urlController,
                          style: const TextStyle(fontSize: 13, fontFamily: 'monospace'),
                          decoration: InputDecoration(
                            labelText: 'Persistent Hub Domain or URL',
                            hintText: 'https://media.yourdomain.com',
                            filled: true,
                            fillColor: DesktopTheme.surfaceLight,
                            border: OutlineInputBorder(borderRadius: BorderRadius.circular(6)),
                          ),
                        ),
                      ),
                      const SizedBox(width: 10),
                      ElevatedButton.icon(
                        onPressed: _isProbing ? null : _saveDomainAndConnect,
                        style: ElevatedButton.styleFrom(
                          backgroundColor: DesktopTheme.accent,
                          foregroundColor: Colors.black,
                          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 16),
                        ),
                        icon: const Icon(Icons.save_outlined, size: 18),
                        label: const Text('Save Domain'),
                      ),
                      const SizedBox(width: 8),
                      OutlinedButton.icon(
                        onPressed: _isProbing ? null : _runHappyEyeballsProbe,
                        style: OutlinedButton.styleFrom(
                          foregroundColor: DesktopTheme.accent,
                          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 16),
                        ),
                        icon: _isProbing
                            ? const SizedBox(
                                width: 16,
                                height: 16,
                                child: CircularProgressIndicator(strokeWidth: 2),
                              )
                            : const Icon(Icons.speed, size: 18),
                        label: const Text('Probe Tiers'),
                      ),
                    ],
                  ),
                  if (_saveStatus != null) ...[
                    const SizedBox(height: 10),
                    Text(
                      _saveStatus!,
                      style: TextStyle(
                        fontSize: 12,
                        color: ref.watch(serverConnectionProvider).isReachable == false
                            ? DesktopTheme.danger
                            : DesktopTheme.success,
                      ),
                    ),
                  ],

                  // Probed results
                  if (_probedCandidates.isNotEmpty) ...[
                    const SizedBox(height: 16),
                    const Text('Probe Results (4-Tier Happy Eyeballs):',
                        style: TextStyle(fontWeight: FontWeight.bold, fontSize: 13)),
                    const SizedBox(height: 8),
                    ..._probedCandidates.map((c) {
                      return Padding(
                        padding: const EdgeInsets.symmetric(vertical: 4),
                        child: Row(
                          children: [
                            Icon(
                              c.isReachable ? Icons.check_circle : Icons.cancel,
                              color: c.isReachable ? DesktopTheme.success : DesktopTheme.danger,
                              size: 16,
                            ),
                            const SizedBox(width: 8),
                            Text('${c.tier.label}: ',
                                style: const TextStyle(fontWeight: FontWeight.bold, fontSize: 12)),
                            Text(c.uri.toString(),
                                style: const TextStyle(fontFamily: 'monospace', fontSize: 11)),
                            const Spacer(),
                            Text(
                              c.isReachable ? '${c.latencyMs}ms' : 'Unreachable',
                              style: TextStyle(
                                fontSize: 11,
                                color: c.isReachable
                                    ? DesktopTheme.textSecondary
                                    : DesktopTheme.danger,
                              ),
                            ),
                          ],
                        ),
                      );
                    }),
                  ],
                ],
              ),
            ),
          ),
          const SizedBox(height: 20),

          // User Profile Card
          Card(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Text('Active Account & Profiles',
                      style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold)),
                  const SizedBox(height: 12),
                  ListTile(
                    contentPadding: EdgeInsets.zero,
                    leading: CircleAvatar(
                      backgroundColor: DesktopTheme.accent.withAlpha(40),
                      child: const Icon(Icons.person, color: DesktopTheme.accent),
                    ),
                    title: Text(authState.account?.username ?? 'Not Signed In',
                        style: const TextStyle(fontWeight: FontWeight.bold)),
                    subtitle: Text('Role: ${authState.account?.role.toJson() ?? 'None'}'),
                    trailing: Wrap(
                      spacing: 8,
                      children: [
                        ElevatedButton(
                          onPressed: () => showServerConnectDialog(
                            context,
                            accentColor: DesktopTheme.accent,
                          ),
                          style: ElevatedButton.styleFrom(
                            backgroundColor: DesktopTheme.accent,
                            foregroundColor: Colors.black,
                          ),
                          child: Text(
                            authState.isAuthenticated ? 'Switch / Hub' : 'Sign In',
                          ),
                        ),
                        OutlinedButton(
                          onPressed: () => ref.read(authNotifierProvider.notifier).logout(),
                          style: OutlinedButton.styleFrom(foregroundColor: DesktopTheme.danger),
                          child: const Text('Log Out'),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 20),

          // Desktop Window & System Tray Card
          Card(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Text('Desktop Window & System Tray',
                      style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold)),
                  const SizedBox(height: 8),
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: const Text('Minimize to System Tray on Close'),
                    subtitle: const Text('Keep background library sync and media transport active'),
                    value: windowState.minimizeToTrayOnClose,
                    activeThumbColor: DesktopTheme.accent,
                    onChanged: (val) => ref
                        .read(desktopWindowTrayProvider.notifier)
                        .setMinimizeToTrayOnClose(val),
                  ),
                  const SizedBox(height: 8),
                  OutlinedButton.icon(
                    onPressed: () =>
                        ref.read(desktopWindowTrayProvider.notifier).minimizeToTray(),
                    icon: const Icon(Icons.vertical_align_bottom, size: 16),
                    label: const Text('Minimize to System Tray'),
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 20),

          // Keyboard Shortcuts Reference
          Card(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Text('Desktop Keyboard Shortcuts',
                      style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold)),
                  const SizedBox(height: 12),
                  const _ShortcutRow(keyLabel: 'Ctrl + 1..5', description: 'Switch between Media, Files, Storage, Hub & Settings'),
                  const _ShortcutRow(keyLabel: 'Ctrl + B', description: 'Toggle navigation sidebar'),
                  const _ShortcutRow(keyLabel: 'Ctrl + M', description: 'Minimize window to system tray'),
                  const _ShortcutRow(keyLabel: 'Ctrl + R', description: 'Refresh library & storage roots'),
                  const _ShortcutRow(keyLabel: 'Space', description: 'Play / Pause video playback'),
                  const _ShortcutRow(keyLabel: 'Left / Right', description: 'Seek backward / forward 10s'),
                  const _ShortcutRow(keyLabel: 'Up / Down', description: 'Adjust volume +/- 5%'),
                  const _ShortcutRow(keyLabel: 'F11', description: 'Toggle fullscreen window mode'),
                  const _ShortcutRow(keyLabel: 'Ctrl + F', description: 'Focus media search bar'),
                  const _ShortcutRow(keyLabel: 'Esc', description: 'Close modal or exit fullscreen'),
                ],
              ),
            ),
          ),
          const SizedBox(height: 20),

          // Offline Cache & Encrypted Downloads Card
          Card(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Text('Offline Cache & Encrypted Downloads',
                      style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold)),
                  const SizedBox(height: 8),
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: const Text('Offline / Airplane Mode'),
                    subtitle: Text(
                      'Play downloaded ChaCha20-Poly1305 containers offline • '
                      '${offlineState.pendingWatchCount} watch bookmark(s) queued',
                      style: const TextStyle(color: DesktopTheme.textMuted, fontSize: 12),
                    ),
                    value: offlineState.isOffline,
                    activeThumbColor: DesktopTheme.accent,
                    onChanged: (val) =>
                        ref.read(offlineModeProvider.notifier).setOfflineMode(val),
                  ),
                  const SizedBox(height: 8),
                  Wrap(
                    spacing: 8,
                    crossAxisAlignment: WrapCrossAlignment.center,
                    children: [
                      const Text('Offline Cap:', style: TextStyle(fontSize: 12)),
                      for (final gb in [1, 4, 16])
                        ChoiceChip(
                          label: Text('$gb GB'),
                          selected: offlineState.storageCapBytes == gb * 1024 * 1024 * 1024,
                          onSelected: (_) => ref
                              .read(offlineModeProvider.notifier)
                              .setStorageCapBytes(gb * 1024 * 1024 * 1024),
                        ),
                      OutlinedButton.icon(
                        onPressed: offlineState.isSyncing
                            ? null
                            : () => ref.read(offlineModeProvider.notifier).reconnectAndSync(),
                        icon: const Icon(Icons.sync, size: 16),
                        label: const Text('Sync Watch History'),
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 20),

          // Desktop BLAKE3 Folder Sync & .umh-versions Card
          Card(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      const Expanded(
                        child: Text(
                          'BLAKE3 Folder Sync & .umh-versions',
                          style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold),
                        ),
                      ),
                      ElevatedButton.icon(
                        onPressed: _showAddFolderPairDialog,
                        style: ElevatedButton.styleFrom(
                          backgroundColor: DesktopTheme.accent,
                          foregroundColor: Colors.black,
                        ),
                        icon: const Icon(Icons.create_new_folder_outlined, size: 16),
                        label: const Text('Add Sync Folder'),
                      ),
                    ],
                  ),
                  const SizedBox(height: 6),
                  Text(
                    syncState.statusMessage,
                    style: TextStyle(
                      fontSize: 12,
                      color: syncState.errorMessage != null
                          ? DesktopTheme.danger
                          : DesktopTheme.textMuted,
                    ),
                  ),
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: const Text('Automatic Background Delta Sync'),
                    subtitle: Text(
                      'Device ID: ${syncState.deviceId} • Conflict-safe .umh-versions snapshots',
                      style: const TextStyle(fontSize: 12, color: DesktopTheme.textMuted),
                    ),
                    value: syncState.autoSyncEnabled,
                    activeThumbColor: DesktopTheme.accent,
                    onChanged: (val) =>
                        ref.read(folderSyncProvider.notifier).setAutoSyncEnabled(val),
                  ),
                  if (syncState.pairs.isEmpty)
                    const Padding(
                      padding: EdgeInsets.symmetric(vertical: 8),
                      child: Text(
                        'No local folders paired yet. Add a folder to sync deltas incrementally with the Hub.',
                        style: TextStyle(fontSize: 12, color: DesktopTheme.textMuted),
                      ),
                    )
                  else
                    ...syncState.pairs.map((pair) {
                      return Container(
                        margin: const EdgeInsets.only(top: 8),
                        padding: const EdgeInsets.all(12),
                        decoration: BoxDecoration(
                          color: DesktopTheme.surfaceLight,
                          borderRadius: BorderRadius.circular(8),
                        ),
                        child: Row(
                          children: [
                            const Icon(Icons.sync_alt, size: 18, color: DesktopTheme.accent),
                            const SizedBox(width: 10),
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    pair.localDirectoryPath,
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: const TextStyle(
                                      fontFamily: 'monospace',
                                      fontSize: 12,
                                      fontWeight: FontWeight.bold,
                                    ),
                                  ),
                                  Text(
                                    'Root: ${pair.remoteRootId}${pair.remoteVirtualPath}',
                                    style: const TextStyle(
                                      fontSize: 11,
                                      color: DesktopTheme.textMuted,
                                    ),
                                  ),
                                ],
                              ),
                            ),
                            TextButton.icon(
                              onPressed: syncState.isSyncing
                                  ? null
                                  : () => ref
                                      .read(folderSyncProvider.notifier)
                                      .syncPairNow(pair.pairId),
                              icon: const Icon(Icons.sync, size: 16),
                              label: const Text('Sync Now'),
                            ),
                            IconButton(
                              tooltip: 'Remove sync pair',
                              icon: const Icon(Icons.delete_outline, size: 18),
                              onPressed: () => ref
                                  .read(folderSyncProvider.notifier)
                                  .removeFolderPair(pair.pairId),
                            ),
                          ],
                        ),
                      );
                    }),
                  if (syncState.conflicts.isNotEmpty) ...[
                    const SizedBox(height: 12),
                    Text(
                      'Active Sync Conflicts (${syncState.conflicts.length})',
                      style: const TextStyle(
                        fontSize: 13,
                        fontWeight: FontWeight.bold,
                        color: DesktopTheme.warning,
                      ),
                    ),
                    ...syncState.conflicts.map((conflict) {
                      return ListTile(
                        dense: true,
                        contentPadding: EdgeInsets.zero,
                        title: Text(conflict.relPath),
                        subtitle: Text(conflict.description, style: const TextStyle(fontSize: 11)),
                        trailing: Wrap(
                          spacing: 6,
                          children: [
                            OutlinedButton(
                              onPressed: () => ref
                                  .read(folderSyncProvider.notifier)
                                  .resolveConflict(conflict, ConflictChoice.keepBoth),
                              child: const Text('Keep Both'),
                            ),
                          ],
                        ),
                      );
                    }),
                  ],
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _ShortcutRow extends StatelessWidget {
  final String keyLabel;
  final String description;

  const _ShortcutRow({required this.keyLabel, required this.description});

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Row(
        children: [
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
            decoration: BoxDecoration(
              color: DesktopTheme.surfaceLight,
              borderRadius: BorderRadius.circular(4),
              border: Border.all(color: DesktopTheme.textMuted.withAlpha(60)),
            ),
            child: Text(
              keyLabel,
              style: const TextStyle(
                fontFamily: 'monospace',
                fontSize: 11,
                fontWeight: FontWeight.bold,
                color: DesktopTheme.accent,
              ),
            ),
          ),
          const SizedBox(width: 16),
          Text(description, style: const TextStyle(fontSize: 13, color: DesktopTheme.textSecondary)),
        ],
      ),
    );
  }
}
