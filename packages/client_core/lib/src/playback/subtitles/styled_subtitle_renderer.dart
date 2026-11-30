import 'package:flutter/material.dart';

class StyledSubtitleCue {
  final int startTimeMs;
  final int endTimeMs;
  final String rawText;
  final String cleanText;
  final bool isBold;
  final bool isItalic;
  final Alignment alignment;
  final Color primaryColor;

  const StyledSubtitleCue({
    required this.startTimeMs,
    required this.endTimeMs,
    required this.rawText,
    required this.cleanText,
    this.isBold = false,
    this.isItalic = false,
    this.alignment = Alignment.bottomCenter,
    this.primaryColor = Colors.white,
  });

  bool matches(int positionMs) => positionMs >= startTimeMs && positionMs <= endTimeMs;
}

class StyledSubtitleEngine {
  final List<StyledSubtitleCue> cues;

  const StyledSubtitleEngine({this.cues = const []});

  List<StyledSubtitleCue> getActiveCues(int positionMs) {
    return cues.where((c) => c.matches(positionMs)).toList();
  }

  static StyledSubtitleEngine parseAss(String assContent) {
    final lines = assContent.replaceAll('\r\n', '\n').replaceAll('\r', '\n').split('\n');
    final cues = <StyledSubtitleCue>[];

    bool inEventsSection = false;

    for (final line in lines) {
      final trimmed = line.trim();
      if (trimmed.isEmpty || trimmed.startsWith(';')) continue;

      if (trimmed.toLowerCase() == '[events]') {
        inEventsSection = true;
        continue;
      }

      if (inEventsSection && trimmed.startsWith('Dialogue:')) {
        // Dialogue: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
        final parts = trimmed.substring('Dialogue:'.length).trim().split(',');
        if (parts.length >= 10) {
          final startMs = _parseAssTime(parts[1].trim());
          final endMs = _parseAssTime(parts[2].trim());
          final rawText = parts.sublist(9).join(',');

          // Parse tags: {\b1}, {\i1}, {\an8}, etc.
          final isBold = rawText.contains(r'{\b1}') || rawText.contains('<b>');
          final isItalic = rawText.contains(r'{\i1}') || rawText.contains('<i>');

          Alignment alignment = Alignment.bottomCenter;
          if (rawText.contains(r'{\an8}')) {
            alignment = Alignment.topCenter;
          } else if (rawText.contains(r'{\an5}')) {
            alignment = Alignment.center;
          }

          // Strip ASS override tags {\...} and HTML tags <...>
          final cleanText = rawText
              .replaceAll(RegExp(r'\{[^}]*\}'), '')
              .replaceAll(RegExp(r'<[^>]*>'), '')
              .replaceAll(r'\N', '\n')
              .replaceAll(r'\n', '\n')
              .trim();

          cues.add(StyledSubtitleCue(
            startTimeMs: startMs,
            endTimeMs: endMs,
            rawText: rawText,
            cleanText: cleanText,
            isBold: isBold,
            isItalic: isItalic,
            alignment: alignment,
          ));
        }
      }
    }

    return StyledSubtitleEngine(cues: cues);
  }

  static int _parseAssTime(String time) {
    // Format: H:MM:SS.CC (centiseconds)
    final parts = time.split(':');
    if (parts.length != 3) return 0;

    final hours = int.tryParse(parts[0]) ?? 0;
    final minutes = int.tryParse(parts[1]) ?? 0;
    final secParts = parts[2].split('.');
    final seconds = int.tryParse(secParts[0]) ?? 0;
    final centisec = secParts.length > 1 ? (int.tryParse(secParts[1]) ?? 0) : 0;

    return (hours * 3600 + minutes * 60 + seconds) * 1000 + centisec * 10;
  }
}
