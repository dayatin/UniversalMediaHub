import 'package:flutter/material.dart';
import 'package:client_core/client_core.dart';
import '../theme/tv_theme.dart';
import 'dpad_focus_builder.dart';

class TvSwimlaneItem {
  final String id;
  final String title;
  final String? subtitle;
  final String? badge;
  final double progress;
  final VoidCallback onSelect;

  const TvSwimlaneItem({
    required this.id,
    required this.title,
    this.subtitle,
    this.badge,
    this.progress = 0.0,
    required this.onSelect,
  });
}

class TvSwimlane extends StatelessWidget {
  final String title;
  final List<TvSwimlaneItem> items;
  final double cardWidth;
  final double cardHeight;

  const TvSwimlane({
    super.key,
    required this.title,
    required this.items,
    this.cardWidth = 200,
    this.cardHeight = 260,
  });

  @override
  Widget build(BuildContext context) {
    if (items.isEmpty) return const SizedBox.shrink();
    final screenWidth = MediaQuery.sizeOf(context).width;
    final hPadding = UmhResponsive.tvHorizontalOverscan(screenWidth);

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: EdgeInsets.symmetric(horizontal: hPadding, vertical: 8),
          child: Text(
            title,
            style: const TextStyle(
              fontSize: 20,
              fontWeight: FontWeight.bold,
              color: TvTheme.textPrimary,
              letterSpacing: 0.3,
            ),
          ),
        ),
        SizedBox(
          height: cardHeight,
          child: FocusTraversalGroup(
            policy: ReadingOrderTraversalPolicy(),
            child: ListView.builder(
            scrollDirection: Axis.horizontal,
            padding: EdgeInsets.symmetric(horizontal: (hPadding - 4).clamp(16.0, 52.0), vertical: 8),
            itemCount: items.length,
            itemBuilder: (context, index) {
              final item = items[index];
              return Container(
                width: cardWidth,
                margin: const EdgeInsets.symmetric(horizontal: 8),
                child: DPadFocusBuilder(
                  onSelect: item.onSelect,
                  borderRadius: BorderRadius.circular(12),
                  builder: (context, isFocused) {
                    return Card(
                      clipBehavior: Clip.antiAlias,
                      margin: EdgeInsets.zero,
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Expanded(
                            child: Container(
                              color: TvTheme.surfaceLight,
                              child: Stack(
                                children: [
                                  Center(
                                    child: Icon(
                                      Icons.movie_outlined,
                                      size: 52,
                                      color: isFocused ? TvTheme.accent : TvTheme.textMuted,
                                    ),
                                  ),
                                  if (item.badge != null)
                                    Positioned(
                                      top: 8,
                                      left: 8,
                                      child: Container(
                                        padding: const EdgeInsets.symmetric(
                                            horizontal: 6, vertical: 2),
                                        decoration: BoxDecoration(
                                          color: Colors.black.withAlpha(200),
                                          borderRadius: BorderRadius.circular(4),
                                          border:
                                              Border.all(color: TvTheme.accent, width: 0.8),
                                        ),
                                        child: Text(
                                          item.badge!,
                                          style: const TextStyle(
                                            color: TvTheme.accent,
                                            fontSize: 9,
                                            fontWeight: FontWeight.bold,
                                          ),
                                        ),
                                      ),
                                    ),
                                ],
                              ),
                            ),
                          ),
                          if (item.progress > 0)
                            LinearProgressIndicator(
                              value: item.progress.clamp(0.0, 1.0),
                              backgroundColor: TvTheme.surfaceLight,
                              color: TvTheme.accent,
                              minHeight: 4,
                            ),
                          Padding(
                            padding: const EdgeInsets.all(10.0),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  item.title,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: TextStyle(
                                    fontWeight: FontWeight.bold,
                                    fontSize: 14,
                                    color: isFocused ? TvTheme.accent : TvTheme.textPrimary,
                                  ),
                                ),
                                if (item.subtitle != null) ...[
                                  const SizedBox(height: 2),
                                  Text(
                                    item.subtitle!,
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: const TextStyle(
                                        fontSize: 12, color: TvTheme.textMuted),
                                  ),
                                ],
                              ],
                            ),
                          ),
                        ],
                      ),
                    );
                  },
                ),
              );
            },
          ),
          ),
        ),
      ],
    );
  }
}
