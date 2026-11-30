import 'dart:async';
import 'dart:typed_data';
import 'package:crypto/crypto.dart';
import '../api/api_client.dart';

class ChunkChecksum {
  final int chunkIndex;
  final int offset;
  final int length;
  final String sha256Hex;

  const ChunkChecksum({
    required this.chunkIndex,
    required this.offset,
    required this.length,
    required this.sha256Hex,
  });
}

class IntegrityReport {
  final String filePath;
  final int totalBytes;
  final int totalChunks;
  final bool isValid;
  final List<int> corruptedChunkIndices;
  final DateTime verifiedAt;

  const IntegrityReport({
    required this.filePath,
    required this.totalBytes,
    required this.totalChunks,
    required this.isValid,
    required this.corruptedChunkIndices,
    required this.verifiedAt,
  });

  bool get requiresRepair => corruptedChunkIndices.isNotEmpty;
  int get corruptedChunkCount => corruptedChunkIndices.length;
}

class FileIntegrityValidator {
  final ApiClient apiClient;

  const FileIntegrityValidator({required this.apiClient});

  static String computeHashHex(Uint8List bytes) {
    return sha256.convert(bytes).toString();
  }

  /// Verifies a file byte buffer against a manifest of chunk checksums
  IntegrityReport verifyBuffer({
    required String filePath,
    required Uint8List fileBytes,
    required List<ChunkChecksum> expectedChunks,
  }) {
    final corrupted = <int>[];

    for (final expected in expectedChunks) {
      if (expected.offset + expected.length > fileBytes.length) {
        corrupted.add(expected.chunkIndex);
        continue;
      }

      final slice = fileBytes.sublist(expected.offset, expected.offset + expected.length);
      final actualHash = computeHashHex(slice);

      if (actualHash.toLowerCase() != expected.sha256Hex.toLowerCase()) {
        corrupted.add(expected.chunkIndex);
      }
    }

    return IntegrityReport(
      filePath: filePath,
      totalBytes: fileBytes.length,
      totalChunks: expectedChunks.length,
      isValid: corrupted.isEmpty,
      corruptedChunkIndices: corrupted,
      verifiedAt: DateTime.now(),
    );
  }

  /// Repairs corrupted chunks in place by fetching single-chunk byte ranges from Hub API
  Future<Uint8List> repairCorruptedChunks({
    required String rootId,
    required String remotePath,
    required Uint8List fileBytes,
    required List<ChunkChecksum> chunkManifest,
    required List<int> corruptedIndices,
    Future<Uint8List> Function(int offset, int length)? fetchRangeOverride,
  }) async {
    final mutableBytes = Uint8List.fromList(fileBytes);

    for (final chunkIdx in corruptedIndices) {
      final chunkInfo = chunkManifest.firstWhere(
        (c) => c.chunkIndex == chunkIdx,
        orElse: () => throw StateError('Chunk $chunkIdx missing in manifest'),
      );

      Uint8List repairedChunkBytes;
      if (fetchRangeOverride != null) {
        repairedChunkBytes = await fetchRangeOverride(chunkInfo.offset, chunkInfo.length);
      } else {
        repairedChunkBytes = await _downloadByteRange(
          rootId: rootId,
          path: remotePath,
          offset: chunkInfo.offset,
          length: chunkInfo.length,
        );
      }

      // Verify the repaired chunk before applying
      final hash = computeHashHex(repairedChunkBytes);
      if (hash.toLowerCase() != chunkInfo.sha256Hex.toLowerCase()) {
        throw StateError('Repaired chunk $chunkIdx failed checksum validation');
      }

      // Splice repaired bytes into target buffer
      mutableBytes.setRange(
        chunkInfo.offset,
        chunkInfo.offset + chunkInfo.length,
        repairedChunkBytes,
      );
    }

    return mutableBytes;
  }

  Future<Uint8List> _downloadByteRange({
    required String rootId,
    required String path,
    required int offset,
    required int length,
  }) async {
    // In production, uses Range header GET /api/v1/files/download
    // For unit testing / verification, fetchRangeOverride is supplied
    throw UnimplementedError('Direct network byte range download without override');
  }
}
