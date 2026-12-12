import 'dart:convert';
import 'dart:typed_data';
import '../models/files.dart';

const int _outLen = 32;
const int _blockLen = 64;
const int _chunkLen = 1024;
const int defaultSyncChunkSizeBytes = 64 * 1024;

const int _flagChunkStart = 1 << 0;
const int _flagChunkEnd = 1 << 1;
const int _flagParent = 1 << 2;
const int _flagRoot = 1 << 3;

final Uint32List _iv = Uint32List.fromList(const [
  0x6A09E667,
  0xBB67AE85,
  0x3C6EF372,
  0xA54FF53A,
  0x510E527F,
  0x9B05688C,
  0x1F83D9AB,
  0x5BE0CD19,
]);

const List<int> _msgPermutation = [
  2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8,
];

int _rotr32(int x, int n) => ((x >>> n) | (x << (32 - n))) & 0xFFFFFFFF;

void _g(Uint32List state, int a, int b, int c, int d, int mx, int my) {
  state[a] = (state[a] + state[b] + mx) & 0xFFFFFFFF;
  state[d] = _rotr32(state[d] ^ state[a], 16);
  state[c] = (state[c] + state[d]) & 0xFFFFFFFF;
  state[b] = _rotr32(state[b] ^ state[c], 12);
  state[a] = (state[a] + state[b] + my) & 0xFFFFFFFF;
  state[d] = _rotr32(state[d] ^ state[a], 8);
  state[c] = (state[c] + state[d]) & 0xFFFFFFFF;
  state[b] = _rotr32(state[b] ^ state[c], 7);
}

void _round(Uint32List state, Uint32List m) {
  // Columns
  _g(state, 0, 4, 8, 12, m[0], m[1]);
  _g(state, 1, 5, 9, 13, m[2], m[3]);
  _g(state, 2, 6, 10, 14, m[4], m[5]);
  _g(state, 3, 7, 11, 15, m[6], m[7]);
  // Diagonals
  _g(state, 0, 5, 10, 15, m[8], m[9]);
  _g(state, 1, 6, 11, 12, m[10], m[11]);
  _g(state, 2, 7, 8, 13, m[12], m[13]);
  _g(state, 3, 4, 9, 14, m[14], m[15]);
}

void _permute(Uint32List m) {
  final copy = Uint32List.fromList(m);
  for (var i = 0; i < 16; i++) {
    m[i] = copy[_msgPermutation[i]];
  }
}

Uint32List _compress(
  Uint32List chainingValue,
  Uint32List blockWords,
  int counter,
  int blockLen,
  int flags,
) {
  final state = Uint32List(16);
  state[0] = chainingValue[0];
  state[1] = chainingValue[1];
  state[2] = chainingValue[2];
  state[3] = chainingValue[3];
  state[4] = chainingValue[4];
  state[5] = chainingValue[5];
  state[6] = chainingValue[6];
  state[7] = chainingValue[7];
  state[8] = _iv[0];
  state[9] = _iv[1];
  state[10] = _iv[2];
  state[11] = _iv[3];
  state[12] = counter & 0xFFFFFFFF;
  state[13] = (counter >> 32) & 0xFFFFFFFF;
  state[14] = blockLen & 0xFFFFFFFF;
  state[15] = flags & 0xFFFFFFFF;

  final block = Uint32List.fromList(blockWords);
  _round(state, block);
  _permute(block);
  _round(state, block);
  _permute(block);
  _round(state, block);
  _permute(block);
  _round(state, block);
  _permute(block);
  _round(state, block);
  _permute(block);
  _round(state, block);
  _permute(block);
  _round(state, block);

  for (var i = 0; i < 8; i++) {
    state[i] ^= state[i + 8];
    state[i + 8] ^= chainingValue[i];
  }
  return state;
}

Uint32List _wordsFromLittleEndianBytes(Uint8List bytes, [int offset = 0, int? count]) {
  final len = count ?? (bytes.length - offset);
  final wordCount = (len + 3) ~/ 4;
  final out = Uint32List(wordCount < 16 ? 16 : wordCount);
  for (var i = 0; i < len; i++) {
    out[i >> 2] |= (bytes[offset + i] & 0xFF) << (8 * (i & 3));
  }
  return out;
}

class _Blake3Output {
  final Uint32List inputChainingValue;
  final Uint32List blockWords;
  final int counter;
  final int blockLen;
  final int flags;

  const _Blake3Output({
    required this.inputChainingValue,
    required this.blockWords,
    required this.counter,
    required this.blockLen,
    required this.flags,
  });

  Uint32List chainingValue() {
    final full = _compress(inputChainingValue, blockWords, counter, blockLen, flags);
    return Uint32List.sublistView(full, 0, 8);
  }

  Uint8List rootOutputBytes([int outLen = _outLen]) {
    final out = Uint8List(outLen);
    var outOffset = 0;
    var outputBlockCounter = 0;
    while (outOffset < outLen) {
      final words = _compress(
        inputChainingValue,
        blockWords,
        outputBlockCounter,
        blockLen,
        flags | _flagRoot,
      );
      for (var w = 0; w < 16 && outOffset < outLen; w++) {
        final word = words[w];
        for (var b = 0; b < 4 && outOffset < outLen; b++) {
          out[outOffset++] = (word >>> (8 * b)) & 0xFF;
        }
      }
      outputBlockCounter++;
    }
    return out;
  }
}

class _ChunkState {
  Uint32List chainingValue;
  final int chunkCounter;
  final Uint8List block = Uint8List(_blockLen);
  int blockLen = 0;
  int blocksCompressed = 0;
  final int flags;

  _ChunkState(this.chainingValue, this.chunkCounter, this.flags);

  int get length => _blockLen * blocksCompressed + blockLen;

  int startFlag() => blocksCompressed == 0 ? _flagChunkStart : 0;

  void update(Uint8List input, int offset, int count) {
    var pos = offset;
    var remaining = count;
    while (remaining > 0) {
      if (blockLen == _blockLen) {
        final blockWords = _wordsFromLittleEndianBytes(block, 0, _blockLen);
        final compressed = _compress(
          chainingValue,
          blockWords,
          chunkCounter,
          _blockLen,
          flags | startFlag(),
        );
        chainingValue = Uint32List.fromList(compressed.sublist(0, 8));
        blocksCompressed++;
        block.fillRange(0, _blockLen, 0);
        blockLen = 0;
      }
      final want = _blockLen - blockLen;
      final take = remaining < want ? remaining : want;
      block.setRange(blockLen, blockLen + take, input, pos);
      blockLen += take;
      pos += take;
      remaining -= take;
    }
  }

  _Blake3Output output() {
    final blockWords = _wordsFromLittleEndianBytes(block, 0, blockLen);
    return _Blake3Output(
      inputChainingValue: chainingValue,
      blockWords: blockWords,
      counter: chunkCounter,
      blockLen: blockLen,
      flags: flags | startFlag() | _flagChunkEnd,
    );
  }
}

_Blake3Output _parentOutput(
  Uint32List leftChildCv,
  Uint32List rightChildCv,
  Uint32List keyWords,
  int flags,
) {
  final blockWords = Uint32List(16);
  blockWords.setRange(0, 8, leftChildCv);
  blockWords.setRange(8, 16, rightChildCv);
  return _Blake3Output(
    inputChainingValue: keyWords,
    blockWords: blockWords,
    counter: 0,
    blockLen: _blockLen,
    flags: _flagParent | flags,
  );
}

Uint32List _parentCv(
  Uint32List leftChildCv,
  Uint32List rightChildCv,
  Uint32List keyWords,
  int flags,
) {
  return _parentOutput(leftChildCv, rightChildCv, keyWords, flags).chainingValue();
}

/// Pure-Dart streaming BLAKE3 cryptographic hasher compatible with Rust `blake3::Hasher`.
class Blake3Hasher {
  final Uint32List _keyWords;
  final int _flags = 0;
  late _ChunkState _chunkState;
  final List<Uint32List> _cvStack = List<Uint32List>.filled(54, Uint32List(8));
  int _cvStackLen = 0;

  Blake3Hasher() : _keyWords = Uint32List.fromList(_iv) {
    _chunkState = _ChunkState(_keyWords, 0, _flags);
  }

  void _pushStack(Uint32List cv) {
    _cvStack[_cvStackLen++] = cv;
  }

  Uint32List _popStack() => _cvStack[--_cvStackLen];

  void _addChunkChainingValue(Uint32List firstCv, int totalChunks) {
    var newCv = firstCv;
    var chunks = totalChunks;
    while ((chunks & 1) == 0) {
      newCv = _parentCv(_popStack(), newCv, _keyWords, _flags);
      chunks >>>= 1;
    }
    _pushStack(newCv);
  }

  void update(List<int> bytes) {
    final input = bytes is Uint8List ? bytes : Uint8List.fromList(bytes);
    var offset = 0;
    var remaining = input.length;

    while (remaining > 0) {
      if (_chunkState.length == _chunkLen) {
        final chunkCv = _chunkState.output().chainingValue();
        final totalChunks = _chunkState.chunkCounter + 1;
        _addChunkChainingValue(chunkCv, totalChunks);
        _chunkState = _ChunkState(_keyWords, totalChunks, _flags);
      }

      final want = _chunkLen - _chunkState.length;
      final take = remaining < want ? remaining : want;
      _chunkState.update(input, offset, take);
      offset += take;
      remaining -= take;
    }
  }

  Uint8List finalizeBytes([int outLen = _outLen]) {
    var output = _chunkState.output();
    var parentNodesRemaining = _cvStackLen;
    while (parentNodesRemaining > 0) {
      parentNodesRemaining--;
      output = _parentOutput(
        _cvStack[parentNodesRemaining],
        output.chainingValue(),
        _keyWords,
        _flags,
      );
    }
    return output.rootOutputBytes(outLen);
  }

  String finalizeHex([int outLen = _outLen]) {
    final digest = finalizeBytes(outLen);
    final sb = StringBuffer();
    for (final b in digest) {
      sb.write(b.toRadixString(16).padLeft(2, '0'));
    }
    return sb.toString();
  }
}

/// Computes lowercase hex BLAKE3 digest for raw byte buffers.
String blake3Hex(List<int> bytes) {
  final hasher = Blake3Hasher();
  hasher.update(bytes);
  return hasher.finalizeHex();
}

/// Computes lowercase hex BLAKE3 digest for UTF-8 string content.
String blake3Utf8Hex(String text) => blake3Hex(utf8.encode(text));

/// Computes full-file and fixed-size per-chunk BLAKE3 metadata matching `umh_core::sync`.
({int totalBytes, String fileBlake3, List<SyncChunkMeta> chunks}) computeBlake3Manifest(
  Uint8List bytes, {
  int chunkSize = defaultSyncChunkSizeBytes,
}) {
  final effectiveChunkSize = chunkSize.clamp(4096, 1024 * 1024);
  final fullHex = blake3Hex(bytes);
  final chunks = <SyncChunkMeta>[];
  var index = 0;
  for (var offset = 0; offset < bytes.length; offset += effectiveChunkSize) {
    final end = (offset + effectiveChunkSize) > bytes.length
        ? bytes.length
        : offset + effectiveChunkSize;
    final slice = Uint8List.sublistView(bytes, offset, end);
    chunks.add(
      SyncChunkMeta(
        index: index++,
        offset: offset,
        len: slice.length,
        blake3: blake3Hex(slice),
      ),
    );
  }
  return (totalBytes: bytes.length, fileBlake3: fullHex, chunks: chunks);
}
