class WebVttCue {
  final int startTimeMs;
  final int endTimeMs;
  final String text;

  const WebVttCue({
    required this.startTimeMs,
    required this.endTimeMs,
    required this.text,
  });

  bool matches(int positionMs) => positionMs >= startTimeMs && positionMs <= endTimeMs;
}

class WebVttSubtitle {
  final List<WebVttCue> cues;

  const WebVttSubtitle({this.cues = const []});

  List<WebVttCue> getActiveCues(int positionMs) {
    return cues.where((c) => c.matches(positionMs)).toList();
  }

  static WebVttSubtitle parse(String vttContent) {
    final lines = vttContent.replaceAll('\r\n', '\n').replaceAll('\r', '\n').split('\n');
    final cues = <WebVttCue>[];

    int i = 0;
    while (i < lines.length) {
      final line = lines[i].trim();
      if (line.isEmpty || line.startsWith('WEBVTT') || line.startsWith('NOTE')) {
        i++;
        continue;
      }

      // Check if line contains timestamp arrow '-->'
      if (line.contains('-->')) {
        final parts = line.split('-->');
        if (parts.length >= 2) {
          final startMs = _parseTimestamp(parts[0].trim());
          // End timestamp might have cue settings after it
          final endParts = parts[1].trim().split(' ');
          final endMs = _parseTimestamp(endParts[0].trim());

          final textLines = <String>[];
          i++;
          while (i < lines.length && lines[i].trim().isNotEmpty) {
            textLines.add(lines[i].trim());
            i++;
          }

          cues.add(WebVttCue(
            startTimeMs: startMs,
            endTimeMs: endMs,
            text: textLines.join('\n'),
          ));
          continue;
        }
      }
      i++;
    }

    return WebVttSubtitle(cues: cues);
  }

  static int _parseTimestamp(String timestamp) {
    final clean = timestamp.replaceAll(',', '.');
    final parts = clean.split(':');
    int hours = 0;
    int minutes = 0;
    double seconds = 0;

    if (parts.length == 3) {
      hours = int.tryParse(parts[0]) ?? 0;
      minutes = int.tryParse(parts[1]) ?? 0;
      seconds = double.tryParse(parts[2]) ?? 0;
    } else if (parts.length == 2) {
      minutes = int.tryParse(parts[0]) ?? 0;
      seconds = double.tryParse(parts[1]) ?? 0;
    }

    return ((hours * 3600 + minutes * 60 + seconds) * 1000).round();
  }
}
