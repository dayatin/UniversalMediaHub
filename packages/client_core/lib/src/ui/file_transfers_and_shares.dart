import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../providers/providers.dart';
import '../sync/transfer_queue_manager.dart';

/// Shared interactive File Upload / Download Queue Bar with Pause/Resume/Cancel controls.
class UmhTransferQueuePanel extends ConsumerWidget {
  final Color accentColor;
  final Color backgroundColor;

  const UmhTransferQueuePanel({
    super.key,
    this.accentColor = Colors.cyanAccent,
    this.backgroundColor = const Color(0xFF111827),
  });

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final filesState = ref.watch(filesNotifierProvider);
    if (filesState.transfers.isEmpty) {
      return const SizedBox.shrink();
    }

    final notifier = ref.read(filesNotifierProvider.notifier);
    final hasDone = filesState.transfers.any((t) => t.isDone);

    return Container(
      constraints: const BoxConstraints(maxHeight: 190),
      decoration: BoxDecoration(
        color: backgroundColor,
        border: Border(top: BorderSide(color: accentColor.withAlpha(70))),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
            child: Row(
              children: [
                Icon(Icons.swap_vert, size: 16, color: accentColor),
                const SizedBox(width: 6),
                Text(
                  'File Transfers (${filesState.transfers.length})',
                  style: const TextStyle(
                    color: Colors.white,
                    fontSize: 12,
                    fontWeight: FontWeight.bold,
                  ),
                ),
                const Spacer(),
                if (hasDone)
                  TextButton(
                    onPressed: notifier.clearCompletedTransfers,
                    child: Text('Clear Done', style: TextStyle(color: accentColor, fontSize: 11)),
                  ),
              ],
            ),
          ),
          Flexible(
            child: ListView.builder(
              shrinkWrap: true,
              itemCount: filesState.transfers.length,
              itemBuilder: (context, idx) {
                final t = filesState.transfers[idx];
                final pct = (t.fraction * 100).round();
                return Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 4),
                  child: Row(
                    children: [
                      Icon(
                        t.direction == TransferDirection.upload
                            ? Icons.cloud_upload_outlined
                            : Icons.cloud_download_outlined,
                        size: 16,
                        color: accentColor,
                      ),
                      const SizedBox(width: 8),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              '${t.path} ($pct% • ${t.status.name})',
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: const TextStyle(color: Colors.white, fontSize: 12),
                            ),
                            const SizedBox(height: 3),
                            LinearProgressIndicator(
                              value: t.fraction,
                              minHeight: 3,
                              backgroundColor: Colors.white12,
                              color: accentColor,
                            ),
                          ],
                        ),
                      ),
                      if (t.status == TransferTaskStatus.running)
                        IconButton(
                          icon: const Icon(Icons.pause, size: 16, color: Colors.white70),
                          tooltip: 'Pause transfer',
                          onPressed: () => notifier.pauseTransfer(t.taskId),
                        ),
                      if (t.status == TransferTaskStatus.paused)
                        IconButton(
                          icon: Icon(Icons.play_arrow, size: 16, color: accentColor),
                          tooltip: 'Resume transfer',
                          onPressed: () => notifier.resumeTransfer(t.taskId),
                        ),
                      if (!t.isDone)
                        IconButton(
                          icon: const Icon(Icons.close, size: 16, color: Colors.redAccent),
                          tooltip: 'Cancel transfer',
                          onPressed: () => notifier.cancelTransfer(t.taskId),
                        ),
                    ],
                  ),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}

/// Interactive dialog to create an Expiring / Password-Protected / Download-Capped Share Link.
Future<void> showUmhCreateShareLinkDialog(
  BuildContext context,
  WidgetRef ref, {
  required String rootId,
  required String path,
  Color accentColor = Colors.cyanAccent,
}) async {
  int expiresInHours = 168; // 7 days default
  final passwordCtrl = TextEditingController();
  final maxDownloadsCtrl = TextEditingController();
  final labelCtrl = TextEditingController();
  String? createdShareUrl;

  await showDialog<void>(
    context: context,
    builder: (ctx) => StatefulBuilder(
      builder: (ctx, setState) => AlertDialog(
        backgroundColor: const Color(0xFF111827),
        title: Row(
          children: [
            Icon(Icons.link, color: accentColor, size: 20),
            const SizedBox(width: 8),
            const Expanded(
              child: Text(
                'Create Expiring Share Link',
                style: TextStyle(color: Colors.white, fontSize: 16),
              ),
            ),
          ],
        ),
        content: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                path,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(color: accentColor, fontFamily: 'monospace', fontSize: 12),
              ),
              const SizedBox(height: 12),
              DropdownButtonFormField<int>(
                initialValue: expiresInHours,
                dropdownColor: const Color(0xFF1F2937),
                decoration: const InputDecoration(
                  labelText: 'Expiration',
                  labelStyle: TextStyle(color: Colors.white70),
                ),
                items: const [
                  DropdownMenuItem(value: 1, child: Text('1 Hour', style: TextStyle(color: Colors.white))),
                  DropdownMenuItem(value: 24, child: Text('24 Hours', style: TextStyle(color: Colors.white))),
                  DropdownMenuItem(value: 168, child: Text('7 Days', style: TextStyle(color: Colors.white))),
                  DropdownMenuItem(value: 720, child: Text('30 Days', style: TextStyle(color: Colors.white))),
                ],
                onChanged: (v) => setState(() => expiresInHours = v ?? 168),
              ),
              const SizedBox(height: 10),
              TextField(
                controller: passwordCtrl,
                obscureText: true,
                style: const TextStyle(color: Colors.white),
                decoration: const InputDecoration(
                  labelText: 'Optional Password',
                  labelStyle: TextStyle(color: Colors.white70),
                ),
              ),
              const SizedBox(height: 10),
              TextField(
                controller: maxDownloadsCtrl,
                keyboardType: TextInputType.number,
                style: const TextStyle(color: Colors.white),
                decoration: const InputDecoration(
                  labelText: 'Max Downloads (optional)',
                  labelStyle: TextStyle(color: Colors.white70),
                ),
              ),
              const SizedBox(height: 10),
              TextField(
                controller: labelCtrl,
                style: const TextStyle(color: Colors.white),
                decoration: const InputDecoration(
                  labelText: 'Label (optional)',
                  labelStyle: TextStyle(color: Colors.white70),
                ),
              ),
              if (createdShareUrl != null) ...[
                const SizedBox(height: 14),
                Container(
                  padding: const EdgeInsets.all(10),
                  decoration: BoxDecoration(
                    color: Colors.black38,
                    borderRadius: BorderRadius.circular(8),
                    border: Border.all(color: accentColor.withAlpha(120)),
                  ),
                  child: SelectableText(
                    createdShareUrl!,
                    style: TextStyle(color: accentColor, fontFamily: 'monospace', fontSize: 12),
                  ),
                ),
              ],
            ],
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: const Text('Close'),
          ),
          if (createdShareUrl != null)
            ElevatedButton.icon(
              icon: const Icon(Icons.copy, size: 16),
              label: const Text('Copy URL'),
              onPressed: () async {
                await Clipboard.setData(ClipboardData(text: createdShareUrl!));
                if (ctx.mounted) {
                  ScaffoldMessenger.of(ctx).showSnackBar(
                    const SnackBar(content: Text('Share URL copied to clipboard')),
                  );
                }
              },
            )
          else
            ElevatedButton(
              onPressed: () async {
                final maxDl = int.tryParse(maxDownloadsCtrl.text.trim());
                final link = await ref.read(filesNotifierProvider.notifier).createExpiringShareLink(
                      rootIdOverride: rootId,
                      path: path,
                      password: passwordCtrl.text.trim(),
                      expiresInHours: expiresInHours,
                      maxDownloads: maxDl,
                      label: labelCtrl.text.trim(),
                    );
                if (link != null && ctx.mounted) {
                  final fullUrl = '${ref.read(apiClientProvider).baseUrl}${link.shareUrl}';
                  setState(() => createdShareUrl = fullUrl);
                }
              },
              child: const Text('Create Link'),
            ),
        ],
      ),
    ),
  );

  passwordCtrl.dispose();
  maxDownloadsCtrl.dispose();
  labelCtrl.dispose();
}

/// Interactive dialog displaying active expiring share links with Copy & Revoke controls.
Future<void> showUmhShareLinksDialog(
  BuildContext context,
  WidgetRef ref, {
  Color accentColor = Colors.cyanAccent,
}) async {
  await ref.read(filesNotifierProvider.notifier).loadShareLinks();
  if (!context.mounted) return;

  await showDialog<void>(
    context: context,
    builder: (ctx) => Consumer(
      builder: (ctx, innerRef, _) {
        final filesState = innerRef.watch(filesNotifierProvider);
        final apiBase = innerRef.read(apiClientProvider).baseUrl;
        return AlertDialog(
          backgroundColor: const Color(0xFF111827),
          title: Row(
            children: [
              Icon(Icons.share, color: accentColor, size: 20),
              const SizedBox(width: 8),
              const Text('Active Share Links', style: TextStyle(color: Colors.white, fontSize: 16)),
            ],
          ),
          content: SizedBox(
            width: 480,
            child: filesState.isSharing
                ? const SizedBox(height: 100, child: Center(child: CircularProgressIndicator()))
                : filesState.shareLinks.isEmpty
                    ? const Padding(
                        padding: EdgeInsets.symmetric(vertical: 24),
                        child: Text(
                          'No expiring share links created yet.',
                          style: TextStyle(color: Colors.white60),
                        ),
                      )
                    : ListView.separated(
                        shrinkWrap: true,
                        itemCount: filesState.shareLinks.length,
                        separatorBuilder: (_, _) => const Divider(color: Colors.white12),
                        itemBuilder: (_, idx) {
                          final link = filesState.shareLinks[idx];
                          final fullUrl = '$apiBase${link.shareUrl}';
                          return ListTile(
                            dense: true,
                            title: Text(
                              link.label?.isNotEmpty == true ? link.label! : link.targetName,
                              style: const TextStyle(color: Colors.white, fontWeight: FontWeight.w600),
                            ),
                            subtitle: Text(
                              '${link.status.toUpperCase()} • ${link.downloadCount}${link.maxDownloads != null ? '/${link.maxDownloads}' : ''} downloads',
                              style: const TextStyle(color: Colors.white60, fontSize: 11),
                            ),
                            trailing: Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                IconButton(
                                  icon: Icon(Icons.copy, size: 16, color: accentColor),
                                  tooltip: 'Copy share link',
                                  onPressed: () => Clipboard.setData(ClipboardData(text: fullUrl)),
                                ),
                                if (link.isActive)
                                  IconButton(
                                    icon: const Icon(Icons.delete_outline, size: 16, color: Colors.redAccent),
                                    tooltip: 'Revoke share link',
                                    onPressed: () => innerRef
                                        .read(filesNotifierProvider.notifier)
                                        .revokeShareLink(link.shareId),
                                  ),
                              ],
                            ),
                          );
                        },
                      ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(),
              child: const Text('Close'),
            ),
          ],
        );
      },
    ),
  );
}
