import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/app_theme.dart';

class FilesScreen extends ConsumerWidget {
  const FilesScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final filesState = ref.watch(filesNotifierProvider);
    final storageState = ref.watch(storageNotifierProvider);

    return Scaffold(
      appBar: AppBar(
        title: const Text('Remote Files'),
        actions: [
          IconButton(
            icon: const Icon(Icons.refresh),
            onPressed: () => ref.read(filesNotifierProvider.notifier).refresh(),
          ),
        ],
      ),
      body: Column(
        children: [
          // Storage Root Selector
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
                        value: filesState.activeRootId ?? storageState.roots.first.id,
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

          // Breadcrumbs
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

          // File List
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
                                  : null,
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
