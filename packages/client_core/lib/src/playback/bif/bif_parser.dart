import 'dart:typed_data';

class BifFrame {
  final int timestampMs;
  final int offset;
  final int length;

  const BifFrame({
    required this.timestampMs,
    required this.offset,
    required this.length,
  });
}

class BifParserException implements Exception {
  final String message;
  const BifParserException(this.message);
  @override
  String toString() => 'BifParserException: $message';
}

class BifParser {
  static const List<int> bifMagic = [0x89, 0x42, 0x49, 0x46, 0x0D, 0x0A, 0x1A, 0x0A]; // \x89BIF\r\n\x1a\n
  static const int headerSize = 64;

  final Uint8List _data;
  final int _imageCount;
  final int _timestampMultiplier;
  final List<BifFrame> _frames;

  BifParser._({
    required this._data,
    required this._imageCount,
    required this._timestampMultiplier,
    required this._frames,
  });

  int get imageCount => _imageCount;
  int get timestampMultiplier => _timestampMultiplier;
  List<BifFrame> get frames => _frames;

  static BifParser parse(Uint8List bytes) {
    if (bytes.length < headerSize) {
      throw const BifParserException('BIF data is too short for valid header');
    }

    // Verify magic
    for (int i = 0; i < bifMagic.length; i++) {
      if (bytes[i] != bifMagic[i]) {
        throw const BifParserException('Invalid BIF magic header');
      }
    }

    final byteData = ByteData.sublistView(bytes);
    final imageCount = byteData.getUint32(12, Endian.little);
    var timestampMultiplier = byteData.getUint32(16, Endian.little);
    if (timestampMultiplier == 0) timestampMultiplier = 1000;

    final frames = <BifFrame>[];
    int indexOffset = headerSize;

    for (int i = 0; i < imageCount; i++) {
      if (indexOffset + 16 > bytes.length) break;

      final ts = byteData.getUint32(indexOffset, Endian.little) * timestampMultiplier;
      final offset = byteData.getUint32(indexOffset + 4, Endian.little);

      // Next entry offset gives length
      final nextOffset = byteData.getUint32(indexOffset + 12, Endian.little);
      final length = nextOffset - offset;

      frames.add(BifFrame(
        timestampMs: ts,
        offset: offset,
        length: length,
      ));

      indexOffset += 8;
    }

    return BifParser._(
      data: bytes,
      imageCount: frames.length,
      timestampMultiplier: timestampMultiplier,
      frames: frames,
    );
  }

  /// Binary search to find the closest thumbnail frame for given timestampMs in O(log N)
  BifFrame? findClosestFrame(int timestampMs) {
    if (_frames.isEmpty) return null;
    if (timestampMs <= _frames.first.timestampMs) return _frames.first;
    if (timestampMs >= _frames.last.timestampMs) return _frames.last;

    int low = 0;
    int high = _frames.length - 1;

    while (low <= high) {
      final mid = (low + high) ~/ 2;
      final current = _frames[mid];

      if (current.timestampMs == timestampMs) {
        return current;
      } else if (current.timestampMs < timestampMs) {
        if (mid + 1 < _frames.length && _frames[mid + 1].timestampMs > timestampMs) {
          // Found interval
          return current;
        }
        low = mid + 1;
      } else {
        high = mid - 1;
      }
    }

    return _frames[low.clamp(0, _frames.length - 1)];
  }

  /// Extracts JPEG/WebP bytes for a given frame
  Uint8List getFrameBytes(BifFrame frame) {
    if (frame.offset + frame.length > _data.length) {
      throw const BifParserException('Frame offset exceeds buffer boundary');
    }
    return Uint8List.sublistView(_data, frame.offset, frame.offset + frame.length);
  }

  /// Helper to create a synthetic BIF byte buffer for unit tests and local generation
  static Uint8List createMockBif({
    required int frameCount,
    required int intervalMs,
    required Uint8List dummyImageBytes,
  }) {
    final builder = BytesBuilder();

    // 1. Magic
    builder.add(bifMagic);
    // 2. Version (uint32 = 0)
    builder.add([0, 0, 0, 0]);
    // 3. Image count (uint32)
    final countBytes = Uint8List(4);
    ByteData.view(countBytes.buffer).setUint32(0, frameCount, Endian.little);
    builder.add(countBytes);
    // 4. Timestamp multiplier (uint32 = 1)
    final multBytes = Uint8List(4);
    ByteData.view(multBytes.buffer).setUint32(0, 1, Endian.little);
    builder.add(multBytes);
    // 5. Reserved 44 bytes zeros
    builder.add(Uint8List(44));

    // Calculate offsets
    final indexSize = (frameCount + 1) * 8;
    int imageOffset = headerSize + indexSize;

    // Index entries
    for (int i = 0; i < frameCount; i++) {
      final tsBytes = Uint8List(4);
      ByteData.view(tsBytes.buffer).setUint32(0, i * intervalMs, Endian.little);
      builder.add(tsBytes);

      final offBytes = Uint8List(4);
      ByteData.view(offBytes.buffer).setUint32(0, imageOffset, Endian.little);
      builder.add(offBytes);

      imageOffset += dummyImageBytes.length;
    }

    // Ending terminator entry (0xFFFFFFFF + end offset)
    final endTs = Uint8List(4);
    ByteData.view(endTs.buffer).setUint32(0, 0xFFFFFFFF, Endian.little);
    builder.add(endTs);

    final endOff = Uint8List(4);
    ByteData.view(endOff.buffer).setUint32(0, imageOffset, Endian.little);
    builder.add(endOff);

    // Image data payloads
    for (int i = 0; i < frameCount; i++) {
      builder.add(dummyImageBytes);
    }

    return builder.toBytes();
  }
}
