import 'dart:convert';
import 'dart:typed_data';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/desktop_theme.dart';

class DesktopFilesView extends ConsumerWidget {
  const DesktopFilesView({super.key});

  Future<void> _showDesktopUploadDialog(
    BuildContext context,
    WidgetRef ref,
    String rootId,
  ) async {
    final nameCtrl = TextEditingController(text: 'desktop-upload.txt');
    final contentCtrl = TextEditingController(text: 'Chunked upload from UMH Desktop');
    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: DesktopTheme.surface,
        title: const Text('Chunked Upload', style: TextStyle(color: DesktopTheme.textPrimary)),
        content: SizedBox(
          width: 420,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              TextField(
                controller: nameCtrl,
                style: const TextStyle(color: DesktopTheme.textPrimary),
                decoration: const InputDecoration(
                  labelText: 'Target Filename',
                  labelStyle: TextStyle(color: DesktopTheme.textSecondary),
                ),
              ),
              const SizedBox(height: 10),
              TextField(
                controller: contentCtrl,
                maxLines: 3,
                style: const TextStyle(color: DesktopTheme.textPrimary),
                decoration: const InputDecoration(
                  labelText: 'Payload Content',
                  labelStyle: TextStyle(color: DesktopTheme.textSecondary),
                ),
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
              final bytes = Uint8List.fromList(utf8.encode(contentCtrl.text));
              Navigator.of(ctx).pop();
              ref.read(filesNotifierProvider.notifier).uploadBytes(
                    fileName: nameCtrl.text,
                    bytes: bytes,
                    rootIdOverride: rootId,
                  );
            },
            child: const Text('Start Upload'),
          ),
        ],
      ),
    );
    nameCtrl.dispose();
    contentCtrl.dispose();
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final filesState = ref.watch(filesNotifierProvider);
    final storageState = ref.watch(storageNotifierProvider);
    final effectiveRootId = filesState.activeRootId ??
        (storageState.roots.isNotEmpty ? storageState.roots.first.id : null);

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
                  'Remote Files',
                  style: TextStyle(
                    fontSize: 20,
                    fontWeight: FontWeight.bold,
                    color: DesktopTheme.textPrimary,
                  ),
                ),
                const SizedBox(width: 12),
                if (storageState.roots.isNotEmpty)
                  ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 160),
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 10),
                      decoration: BoxDecoration(
                        color: DesktopTheme.surfaceLight,
                        borderRadius: BorderRadius.circular(6),
                      ),
                      child: DropdownButtonHideUnderline(
                        child: DropdownButton<String>(
                          isExpanded: true,
                          value: effectiveRootId,
                          dropdownColor: DesktopTheme.surface,
                          items: storageState.roots.map((root) {
                            return DropdownMenuItem<String>(
                              value: root.id,
                              child: Text(
                                root.name,
                                overflow: TextOverflow.ellipsis,
                                style: const TextStyle(fontSize: 13),
                              ),
                            );
                          }).toList(),
                          onChanged: (id) {
                            if (id != null) {
                              ref.read(filesNotifierProvider.notifier).selectRoot(id);
                            }
                          },
                        ),
                      ),
                    ),
                  ),
                const SizedBox(width: 8),
                IconButton(
                  icon: const Icon(Icons.arrow_upward, size: 18),
                  tooltip: 'Go to parent directory',
                  onPressed: filesState.currentPath != '/'
                      ? () => ref.read(filesNotifierProvider.notifier).navigateUp()
                      : null,
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: Container(
                    padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                    decoration: BoxDecoration(
                      color: DesktopTheme.surfaceLight,
                      borderRadius: BorderRadius.circular(6),
                    ),
                    child: Text(
                      filesState.currentPath,
                      style: const TextStyle(
                        fontFamily: 'monospace',
                        fontSize: 12,
                        color: DesktopTheme.accent,
                      ),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                if (effectiveRootId != null)
                  IconButton(
                    icon: const Icon(Icons.cloud_upload_outlined, size: 20),
                    tooltip: 'Upload File',
                    onPressed: () => _showDesktopUploadDialog(context, ref, effectiveRootId),
                  ),
                Builder(
                  builder: (ctx) {
                    final syncState = ref.watch(folderSyncProvider);
                    final hasPairs = syncState.pairs.isNotEmpty;
                    return IconButton(
                      icon: Icon(
                        Icons.sync,
                        size: 20,
                        color: hasPairs ? DesktopTheme.accent : null,
                      ),
                      tooltip: hasPairs
                          ? 'Sync ${syncState.pairs.length} Paired Folder(s) Now'
                          : 'BLAKE3 Folder Sync (Configure in Settings)',
                      onPressed: syncState.isSyncing
                          ? null
                          : () {
                              if (hasPairs) {
                                for (final pair in syncState.pairs) {
                                  ref.read(folderSyncProvider.notifier).syncPairNow(pair.pairId);
                                }
                              } else {
                                ScaffoldMessenger.of(ctx).showSnackBar(
                                  const SnackBar(
                                    content: Text(
                                      'Configure local folder sync pairs in Settings -> BLAKE3 Folder Sync.',
                                    ),
                                  ),
                                );
                              }
                            },
                    );
                  },
                ),
                IconButton(
                  icon: const Icon(Icons.link, size: 20),
                  tooltip: 'Active Share Links',
                  onPressed: () =>
                      showUmhShareLinksDialog(context, ref, accentColor: DesktopTheme.accent),
                ),
                IconButton(
                  icon: const Icon(Icons.refresh, size: 20),
                  onPressed: () => ref.read(filesNotifierProvider.notifier).refresh(),
                  tooltip: 'Refresh Directory',
                ),
              ],
            ),
          ),
          Expanded(
            child: filesState.isLoading
                ? const Center(child: CircularProgressIndicator(color: DesktopTheme.accent))
                : filesState.nodes.isEmpty
                    ? const Center(
                        child: Text(
                          'No files in current path',
                          style: TextStyle(color: DesktopTheme.textMuted),
                        ),
                      )
                    : ListView.separated(
                        itemCount: filesState.nodes.length,
                        separatorBuilder: (context, index) =>
                            const Divider(height: 1, color: DesktopTheme.surfaceLight),
                        itemBuilder: (context, index) {
                          final node = filesState.nodes[index];
                          return ListTile(
                            leading: Icon(
                              node.isDirectory ? Icons.folder : Icons.insert_drive_file,
                              color: node.isDirectory
                                  ? DesktopTheme.accent
                                  : DesktopTheme.textMuted,
                              size: 20,
                            ),
                            title: Text(
                              node.name,
                              style: const TextStyle(
                                fontSize: 13,
                                fontWeight: FontWeight.w500,
                                color: DesktopTheme.textPrimary,
                              ),
                            ),
                            subtitle: node.blake3Hash != null
                                ? Text(
                                    'BLAKE3: ${node.blake3Hash}',
                                    style: const TextStyle(
                                      fontFamily: 'monospace',
                                      fontSize: 10,
                                      color: DesktopTheme.textMuted,
                                    ),
                                  )
                                : null,
                            trailing: Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                Text(
                                  node.isDirectory ? 'DIR' : _formatFileSize(node.sizeBytes),
                                  style: const TextStyle(
                                      fontSize: 12, color: DesktopTheme.textSecondary),
                                ),
                                if (!node.isDirectory) ...[
                                  const SizedBox(width: 8),
                                  IconButton(
                                    icon: const Icon(Icons.download_outlined,
                                        size: 18, color: DesktopTheme.accent),
                                    tooltip: 'Download (Resumable)',
                                    onPressed: () => ref
                                        .read(filesNotifierProvider.notifier)
                                        .downloadFile(node: node),
                                  ),
                                  IconButton(
                                    icon: const Icon(Icons.share_outlined,
                                        size: 18, color: DesktopTheme.textSecondary),
                                    tooltip: 'Create Expiring Share Link',
                                    onPressed: () => showUmhCreateShareLinkDialog(
                                      context,
                                      ref,
                                      rootId: node.rootId.isNotEmpty
                                          ? node.rootId
                                          : (effectiveRootId ?? ''),
                                      path: node.path,
                                      accentColor: DesktopTheme.accent,
                                    ),
                                  ),
                                ],
                              ],
                            ),
                            onTap: () {
                              if (node.isDirectory) {
                                ref.read(filesNotifierProvider.notifier).navigateTo(node.path);
                              }
                            },
                          );
                        },
                      ),
          ),
          const UmhTransferQueuePanel(
            accentColor: DesktopTheme.accent,
            backgroundColor: DesktopTheme.surface,
          ),
        ],
      ),
    );
  }

  String _formatFileSize(int bytes) {
    if (bytes < 1024) return '$bytes B';
    if (bytes < 1024 * 1024) return '${(bytes / 1024).toStringAsFixed(1)} KB';
    if (bytes < 1024 * 1024 * 1024) return '${(bytes / (1024 * 1024)).toStringAsFixed(1)} MB';
    return '${(bytes / (1024 * 1024 * 1024)).toStringAsFixed(2)} GB';
  }
}
