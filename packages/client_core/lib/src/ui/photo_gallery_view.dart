import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../models/media.dart';
import '../providers/providers.dart';
import 'responsive_breakpoints.dart';

/// Shows an interactive full-resolution Photo Viewer dialog with EXIF metadata.
Future<void> showUmhPhotoViewerDialog(
  BuildContext context,
  WidgetRef ref,
  Photo photo, {
  Color accentColor = Colors.cyanAccent,
}) {
  final apiClient = ref.read(apiClientProvider);
  final imageUrl = apiClient.getPhotoFileUrl(photo.id);
  final headers = apiClient.playbackHttpHeaders();

  return showDialog<void>(
    context: context,
    builder: (ctx) => Dialog(
      backgroundColor: const Color(0xFF0A0F1A),
      insetPadding: const EdgeInsets.all(20),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 900, maxHeight: 720),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
              child: Row(
                children: [
                  Icon(Icons.photo, color: accentColor, size: 20),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      photo.filename,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        color: Colors.white,
                        fontWeight: FontWeight.bold,
                        fontSize: 15,
                      ),
                    ),
                  ),
                  IconButton(
                    icon: const Icon(Icons.close, color: Colors.white70),
                    onPressed: () => Navigator.of(ctx).pop(),
                    tooltip: 'Close photo viewer',
                  ),
                ],
              ),
            ),
            Expanded(
              child: InteractiveViewer(
                child: Center(
                  child: Image.network(
                    imageUrl,
                    headers: headers.isEmpty ? null : headers,
                    fit: BoxFit.contain,
                    errorBuilder: (_, _, _) => Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Icon(Icons.broken_image_outlined, size: 56, color: accentColor.withAlpha(160)),
                        const SizedBox(height: 8),
                        Text(
                          photo.filename,
                          style: const TextStyle(color: Colors.white70, fontSize: 13),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
              decoration: const BoxDecoration(
                color: Color(0xFF111827),
                border: Border(top: BorderSide(color: Color(0xFF1F2937))),
              ),
              child: Wrap(
                spacing: 12,
                runSpacing: 6,
                children: [
                  _ExifBadge(
                    icon: Icons.calendar_today,
                    label: photo.takenAt.toIso8601String().split('T').first,
                  ),
                  if (photo.width > 0 && photo.height > 0)
                    _ExifBadge(
                      icon: Icons.aspect_ratio,
                      label: '${photo.width}x${photo.height}',
                    ),
                  if (photo.cameraModel != null && photo.cameraModel!.isNotEmpty)
                    _ExifBadge(
                      icon: Icons.camera_alt_outlined,
                      label: '${photo.cameraMake ?? ''} ${photo.cameraModel}'.trim(),
                    ),
                  if (photo.hasGps)
                    _ExifBadge(
                      icon: Icons.location_on_outlined,
                      label: photo.gpsLatitude != null && photo.gpsLongitude != null
                          ? '${photo.gpsLatitude!.toStringAsFixed(3)}, ${photo.gpsLongitude!.toStringAsFixed(3)}'
                          : 'Geotagged',
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    ),
  );
}

class _ExifBadge extends StatelessWidget {
  final IconData icon;
  final String label;

  const _ExifBadge({required this.icon, required this.label});

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Icon(icon, size: 13, color: Colors.white60),
        const SizedBox(width: 4),
        Text(
          label,
          style: const TextStyle(color: Colors.white70, fontSize: 12),
        ),
      ],
    );
  }
}

/// Shared Photo Gallery / Timeline Sliver for mobile and desktop shells.
class UmhPhotoTimelineSliver extends ConsumerWidget {
  final List<Photo> photos;
  final PhotoTimeline? timeline;
  final Color accentColor;
  final Color surfaceColor;
  final Color mutedTextColor;

  const UmhPhotoTimelineSliver({
    super.key,
    required this.photos,
    this.timeline,
    this.accentColor = Colors.cyanAccent,
    this.surfaceColor = const Color(0xFF1F2937),
    this.mutedTextColor = Colors.white54,
  });

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final activePhotos = timeline != null && timeline!.photos.isNotEmpty ? timeline!.photos : photos;
    if (activePhotos.isEmpty) {
      return SliverFillRemaining(
        hasScrollBody: false,
        child: Center(
          child: Text(
            'No photos indexed yet',
            style: TextStyle(color: mutedTextColor),
          ),
        ),
      );
    }

    final apiClient = ref.read(apiClientProvider);
    final headers = apiClient.playbackHttpHeaders();
    final buckets = timeline?.buckets ?? const <PhotoTimelineBucket>[];

    if (buckets.isEmpty) {
      return _buildGridSliver(context, ref, activePhotos, apiClient.getPhotoThumbnailUrl, headers);
    }

    return SliverList(
      delegate: SliverChildBuilderDelegate(
        (context, bucketIdx) {
          final bucket = buckets[bucketIdx];
          final start = bucket.startIndex.clamp(0, activePhotos.length);
          final end = (bucket.startIndex + bucket.count).clamp(start, activePhotos.length);
          final slice = activePhotos.sublist(start, end);
          return Padding(
            padding: const EdgeInsets.only(bottom: 16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
                  child: Row(
                    children: [
                      Icon(Icons.calendar_month, size: 15, color: accentColor),
                      const SizedBox(width: 6),
                      Text(
                        bucket.label.isNotEmpty ? bucket.label : bucket.key,
                        style: const TextStyle(
                          fontWeight: FontWeight.bold,
                          fontSize: 14,
                          color: Colors.white,
                        ),
                      ),
                      const SizedBox(width: 8),
                      Container(
                        padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                        decoration: BoxDecoration(
                          color: surfaceColor,
                          borderRadius: BorderRadius.circular(10),
                        ),
                        child: Text(
                          '${slice.length}',
                          style: TextStyle(fontSize: 11, color: mutedTextColor),
                        ),
                      ),
                    ],
                  ),
                ),
                GridView.builder(
                  shrinkWrap: true,
                  physics: const NeverScrollableScrollPhysics(),
                  padding: const EdgeInsets.symmetric(horizontal: 16),
                  gridDelegate: SliverGridDelegateWithMaxCrossAxisExtent(
                    maxCrossAxisExtent: UmhResponsive.gridMaxExtent(MediaQuery.sizeOf(context).width),
                    crossAxisSpacing: 8,
                    mainAxisSpacing: 8,
                    childAspectRatio: 1.0,
                  ),
                  itemCount: slice.length,
                  itemBuilder: (ctx, i) => _PhotoTile(
                    photo: slice[i],
                    thumbUrl: apiClient.getPhotoThumbnailUrl(slice[i].id),
                    headers: headers,
                    surfaceColor: surfaceColor,
                    accentColor: accentColor,
                    onTap: () => showUmhPhotoViewerDialog(ctx, ref, slice[i], accentColor: accentColor),
                  ),
                ),
              ],
            ),
          );
        },
        childCount: buckets.length,
      ),
    );
  }

  Widget _buildGridSliver(
    BuildContext context,
    WidgetRef ref,
    List<Photo> items,
    String Function(String id) thumbUrlFor,
    Map<String, String> headers,
  ) {
    return SliverPadding(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
      sliver: SliverGrid(
        gridDelegate: SliverGridDelegateWithMaxCrossAxisExtent(
          maxCrossAxisExtent: UmhResponsive.gridMaxExtent(MediaQuery.sizeOf(context).width),
          crossAxisSpacing: 8,
          mainAxisSpacing: 8,
          childAspectRatio: 1.0,
        ),
        delegate: SliverChildBuilderDelegate(
          (ctx, idx) {
            final photo = items[idx];
            return _PhotoTile(
              photo: photo,
              thumbUrl: thumbUrlFor(photo.id),
              headers: headers,
              surfaceColor: surfaceColor,
              accentColor: accentColor,
              onTap: () => showUmhPhotoViewerDialog(ctx, ref, photo, accentColor: accentColor),
            );
          },
          childCount: items.length,
        ),
      ),
    );
  }
}

class _PhotoTile extends StatelessWidget {
  final Photo photo;
  final String thumbUrl;
  final Map<String, String> headers;
  final Color surfaceColor;
  final Color accentColor;
  final VoidCallback onTap;

  const _PhotoTile({
    required this.photo,
    required this.thumbUrl,
    required this.headers,
    required this.surfaceColor,
    required this.accentColor,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    return Material(
      color: surfaceColor,
      borderRadius: BorderRadius.circular(8),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: onTap,
        child: Stack(
          fit: StackFit.expand,
          children: [
            Image.network(
              thumbUrl,
              headers: headers.isEmpty ? null : headers,
              fit: BoxFit.cover,
              errorBuilder: (_, _, _) => Container(
                color: surfaceColor,
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    Icon(Icons.photo_camera_outlined, color: accentColor.withAlpha(180), size: 28),
                    const SizedBox(height: 4),
                    Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 6),
                      child: Text(
                        photo.filename,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: const TextStyle(fontSize: 10, color: Colors.white70),
                      ),
                    ),
                  ],
                ),
              ),
            ),
            if (photo.hasGps)
              Positioned(
                right: 6,
                bottom: 6,
                child: Container(
                  padding: const EdgeInsets.all(3),
                  decoration: BoxDecoration(
                    color: Colors.black.withAlpha(180),
                    borderRadius: BorderRadius.circular(6),
                  ),
                  child: Icon(Icons.location_on, size: 12, color: accentColor),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
