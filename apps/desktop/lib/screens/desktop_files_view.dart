import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/desktop_theme.dart';

class DesktopFilesView extends ConsumerWidget {
  const DesktopFilesView({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final filesState = ref.watch(filesNotifierProvider);
    final storageState = ref.watch(storageNotifierProvider);

    return Scaffold(
      backgroundColor: DesktopTheme.background,
      body: Column(
        children: [
          // Toolbar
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
                // Root Dropdown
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
                          value: filesState.activeRootId ?? storageState.roots.first.id,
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
                // Up button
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
                const SizedBox(width: 12),
                IconButton(
                  icon: const Icon(Icons.refresh, size: 20),
                  onPressed: () => ref.read(filesNotifierProvider.notifier).refresh(),
                  tooltip: 'Refresh Directory',
                ),
              ],
            ),
          ),

          // File Table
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
                            trailing: Text(
                              node.isDirectory ? 'DIR' : _formatFileSize(node.sizeBytes),
                              style: const TextStyle(fontSize: 12, color: DesktopTheme.textSecondary),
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
