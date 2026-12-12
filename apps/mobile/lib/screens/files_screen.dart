import 'dart:convert';
import 'dart:typed_data';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/app_theme.dart';

class FilesScreen extends ConsumerWidget {
  const FilesScreen({super.key});

  Future<void> _showQuickUploadDialog(BuildContext context, WidgetRef ref, String rootId) async {
    final nameCtrl = TextEditingController(text: 'notes.txt');
    final contentCtrl = TextEditingController(text: 'Uploaded from UMH Mobile');
    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: AppTheme.surface,
        title: const Text('Upload File Chunked', style: TextStyle(color: AppTheme.textPrimary)),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            TextField(
              controller: nameCtrl,
              style: const TextStyle(color: AppTheme.textPrimary),
              decoration: const InputDecoration(
                labelText: 'Filename',
                labelStyle: TextStyle(color: AppTheme.textSecondary),
              ),
            ),
            const SizedBox(height: 10),
            TextField(
              controller: contentCtrl,
              maxLines: 3,
              style: const TextStyle(color: AppTheme.textPrimary),
              decoration: const InputDecoration(
                labelText: 'File Content / Payload',
                labelStyle: TextStyle(color: AppTheme.textSecondary),
              ),
            ),
          ],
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
            child: const Text('Upload'),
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
      appBar: AppBar(
        title: const Text('Remote Files'),
        actions: [
          if (effectiveRootId != null)
            IconButton(
              icon: const Icon(Icons.cloud_upload_outlined),
              tooltip: 'Upload file',
              onPressed: () => _showQuickUploadDialog(context, ref, effectiveRootId),
            ),
          IconButton(
            icon: const Icon(Icons.link),
            tooltip: 'Active Share Links',
            onPressed: () => showUmhShareLinksDialog(context, ref, accentColor: AppTheme.accent),
          ),
          IconButton(
            icon: const Icon(Icons.refresh),
            tooltip: 'Refresh directory',
            onPressed: () => ref.read(filesNotifierProvider.notifier).refresh(),
          ),
        ],
      ),
      body: Column(
        children: [
          if (storageState.roots.isNotEmpty)
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
              color: AppTheme.surface,
              child: Row(
                children: [
                  const Icon(Icons.storage, color: AppTheme.accent, size: 20),
                  const SizedBox(width: 8),
                  Expanded(
                    child: DropdownButtonHideUnderline(
                      child: DropdownButton<String>(
                        isExpanded: true,
                        value: effectiveRootId,
                        dropdownColor: AppTheme.surface,
                        items: storageState.roots.map((root) {
                          return DropdownMenuItem<String>(
                            value: root.id,
                            child: Text(
                              root.name,
                              style: const TextStyle(color: AppTheme.textPrimary, fontSize: 14),
                            ),
                          );
                        }).toList(),
                        onChanged: (rootId) {
                          if (rootId != null) {
                            ref.read(filesNotifierProvider.notifier).selectRoot(rootId);
                          }
                        },
                      ),
                    ),
                  ),
                ],
              ),
            ),
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
            color: AppTheme.surfaceLight.withAlpha(100),
            child: Row(
              children: [
                if (filesState.currentPath != '/' && filesState.currentPath.isNotEmpty)
                  IconButton(
                    icon: const Icon(Icons.arrow_upward, size: 18, color: AppTheme.accent),
                    padding: EdgeInsets.zero,
                    constraints: const BoxConstraints(),
                    onPressed: () => ref.read(filesNotifierProvider.notifier).navigateUp(),
                  ),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    filesState.currentPath,
                    style: const TextStyle(
                      fontFamily: 'monospace',
                      fontSize: 12,
                      color: AppTheme.textSecondary,
                    ),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ],
            ),
          ),
          Expanded(
            child: filesState.isLoading
                ? const Center(child: CircularProgressIndicator(color: AppTheme.accent))
                : filesState.nodes.isEmpty
                    ? const Center(
                        child: Text(
                          'No files in this directory',
                          style: TextStyle(color: AppTheme.textMuted),
                        ),
                      )
                    : RefreshIndicator(
                        color: AppTheme.accent,
                        onRefresh: () => ref.read(filesNotifierProvider.notifier).refresh(),
                        child: ListView.separated(
                          itemCount: filesState.nodes.length,
                          separatorBuilder: (context, index) =>
                              const Divider(height: 1, color: AppTheme.surfaceLight),
                          itemBuilder: (context, index) {
                            final node = filesState.nodes[index];
                            return ListTile(
                              leading: Icon(
                                node.isDirectory ? Icons.folder : Icons.insert_drive_file,
                                color: node.isDirectory ? AppTheme.accent : AppTheme.textMuted,
                              ),
                              title: Text(
                                node.name,
                                style: const TextStyle(
                                  color: AppTheme.textPrimary,
                                  fontSize: 14,
                                  fontWeight: FontWeight.w500,
                                ),
                              ),
                              subtitle: Text(
                                node.isDirectory ? 'Directory' : _formatFileSize(node.sizeBytes),
                                style: const TextStyle(color: AppTheme.textMuted, fontSize: 12),
                              ),
                              trailing: node.isDirectory
                                  ? const Icon(Icons.chevron_right, color: AppTheme.textMuted)
                                  : Row(
                                      mainAxisSize: MainAxisSize.min,
                                      children: [
                                        IconButton(
                                          icon: const Icon(Icons.download_outlined,
                                              size: 20, color: AppTheme.accent),
                                          tooltip: 'Download (Resumable)',
                                          onPressed: () => ref
                                              .read(filesNotifierProvider.notifier)
                                              .downloadFile(node: node),
                                        ),
                                        IconButton(
                                          icon: const Icon(Icons.share_outlined,
                                              size: 20, color: AppTheme.textSecondary),
                                          tooltip: 'Create Expiring Share Link',
                                          onPressed: () => showUmhCreateShareLinkDialog(
                                            context,
                                            ref,
                                            rootId: node.rootId.isNotEmpty
                                                ? node.rootId
                                                : (effectiveRootId ?? ''),
                                            path: node.path,
                                            accentColor: AppTheme.accent,
                                          ),
                                        ),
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
          ),
          const UmhTransferQueuePanel(
            accentColor: AppTheme.accent,
            backgroundColor: AppTheme.surface,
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
