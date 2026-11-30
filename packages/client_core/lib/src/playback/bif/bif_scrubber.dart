import 'dart:typed_data';
import 'bif_parser.dart';

class BifThumbnailPreview {
  final int timestampMs;
  final String formattedTime;
  final Uint8List imageBytes;

  const BifThumbnailPreview({
    required this.timestampMs,
    required this.formattedTime,
    required this.imageBytes,
  });
}

class BifScrubber {
  final BifParser? parser;

  const BifScrubber({this.parser});

  bool get hasThumbnails => parser != null && parser!.frames.isNotEmpty;

  BifThumbnailPreview? getPreviewAt(int timestampMs) {
    if (parser == null) return null;

    final frame = parser!.findClosestFrame(timestampMs);
    if (frame == null) return null;

    final imageBytes = parser!.getFrameBytes(frame);
    final formattedTime = _formatTime(timestampMs);

    return BifThumbnailPreview(
      timestampMs: timestampMs,
      formattedTime: formattedTime,
      imageBytes: imageBytes,
    );
  }

  String _formatTime(int ms) {
    final totalSeconds = ms ~/ 1000;
    final hours = totalSeconds ~/ 3600;
    final minutes = (totalSeconds % 3600) ~/ 60;
    final seconds = totalSeconds % 60;

    if (hours > 0) {
      return '$hours:${minutes.toString().padLeft(2, '0')}:${seconds.toString().padLeft(2, '0')}';
    }
    return '${minutes.toString().padLeft(2, '0')}:${seconds.toString().padLeft(2, '0')}';
  }
}
