import 'dart:typed_data';

/// Pure-Dart RFC 8439 ChaCha20-Poly1305 AEAD implementation matching `crates/umh-crypto`.
class ChaCha20Poly1305Cipher {
  static const int keyLength = 32;
  static const int nonceLength = 12;
  static const int tagLength = 16;

  static final BigInt _poly1305Prime = (BigInt.one << 130) - BigInt.from(5);
  static final BigInt _clampR = BigInt.parse('0ffffffc0ffffffc0ffffffc0fffffff', radix: 16);

  static Uint8List encrypt({
    required Uint8List key,
    required Uint8List nonce,
    required Uint8List plaintext,
    Uint8List? aad,
  }) {
    if (key.length != keyLength) {
      throw ArgumentError.value(key.length, 'key', 'ChaCha20-Poly1305 requires a 32-byte key');
    }
    if (nonce.length != nonceLength) {
      throw ArgumentError.value(nonce.length, 'nonce', 'ChaCha20-Poly1305 requires a 12-byte nonce');
    }

    final otk = _poly1305KeyGen(key, nonce);
    final ciphertext = _chacha20Xor(key, 1, nonce, plaintext);
    final macData = _buildAeadMacInput(aad ?? Uint8List(0), ciphertext);
    final tag = _poly1305Mac(macData, otk);

    final out = Uint8List(ciphertext.length + tagLength);
    out.setRange(0, ciphertext.length, ciphertext);
    out.setRange(ciphertext.length, out.length, tag);
    return out;
  }

  static Uint8List? decrypt({
    required Uint8List key,
    required Uint8List nonce,
    required Uint8List ciphertextWithTag,
    Uint8List? aad,
  }) {
    if (key.length != keyLength || nonce.length != nonceLength || ciphertextWithTag.length < tagLength) {
      return null;
    }

    final split = ciphertextWithTag.length - tagLength;
    final ciphertext = Uint8List.sublistView(ciphertextWithTag, 0, split);
    final receivedTag = Uint8List.sublistView(ciphertextWithTag, split);

    final otk = _poly1305KeyGen(key, nonce);
    final macData = _buildAeadMacInput(aad ?? Uint8List(0), ciphertext);
    final expectedTag = _poly1305Mac(macData, otk);

    var diff = 0;
    for (var i = 0; i < tagLength; i++) {
      diff |= receivedTag[i] ^ expectedTag[i];
    }
    if (diff != 0) return null;

    return _chacha20Xor(key, 1, nonce, ciphertext);
  }

  static int _rotl32(int v, int n) {
    final u = v & 0xffffffff;
    return ((u << n) | (u >>> (32 - n))) & 0xffffffff;
  }

  static void _quarterRound(Uint32List s, int a, int b, int c, int d) {
    s[a] = (s[a] + s[b]) & 0xffffffff;
    s[d] = _rotl32(s[d] ^ s[a], 16);

    s[c] = (s[c] + s[d]) & 0xffffffff;
    s[b] = _rotl32(s[b] ^ s[c], 12);

    s[a] = (s[a] + s[b]) & 0xffffffff;
    s[d] = _rotl32(s[d] ^ s[a], 8);

    s[c] = (s[c] + s[d]) & 0xffffffff;
    s[b] = _rotl32(s[b] ^ s[c], 7);
  }

  static Uint8List _chacha20Block(Uint8List key, int counter, Uint8List nonce) {
    final initial = Uint32List(16);
    initial[0] = 0x61707865;
    initial[1] = 0x3320646e;
    initial[2] = 0x79622d32;
    initial[3] = 0x6b206574;

    final keyBd = ByteData.sublistView(key);
    for (var i = 0; i < 8; i++) {
      initial[4 + i] = keyBd.getUint32(i * 4, Endian.little);
    }

    initial[12] = counter & 0xffffffff;
    final nonceBd = ByteData.sublistView(nonce);
    initial[13] = nonceBd.getUint32(0, Endian.little);
    initial[14] = nonceBd.getUint32(4, Endian.little);
    initial[15] = nonceBd.getUint32(8, Endian.little);

    final working = Uint32List.fromList(initial);
    for (var round = 0; round < 10; round++) {
      _quarterRound(working, 0, 4, 8, 12);
      _quarterRound(working, 1, 5, 9, 13);
      _quarterRound(working, 2, 6, 10, 14);
      _quarterRound(working, 3, 7, 11, 15);
      _quarterRound(working, 0, 5, 10, 15);
      _quarterRound(working, 1, 6, 11, 12);
      _quarterRound(working, 2, 7, 8, 13);
      _quarterRound(working, 3, 4, 9, 14);
    }

    final out = Uint8List(64);
    final outBd = ByteData.sublistView(out);
    for (var i = 0; i < 16; i++) {
      outBd.setUint32(i * 4, (working[i] + initial[i]) & 0xffffffff, Endian.little);
    }
    return out;
  }

  static Uint8List _chacha20Xor(Uint8List key, int initialCounter, Uint8List nonce, Uint8List input) {
    final output = Uint8List(input.length);
    var counter = initialCounter;
    var offset = 0;

    while (offset < input.length) {
      final keystream = _chacha20Block(key, counter, nonce);
      final chunkLen = (input.length - offset) < 64 ? (input.length - offset) : 64;
      for (var i = 0; i < chunkLen; i++) {
        output[offset + i] = input[offset + i] ^ keystream[i];
      }
      offset += chunkLen;
      counter++;
    }
    return output;
  }

  static Uint8List _poly1305KeyGen(Uint8List key, Uint8List nonce) {
    final block = _chacha20Block(key, 0, nonce);
    return Uint8List.sublistView(block, 0, 32);
  }

  static BigInt _bytesLeToBigInt(Uint8List bytes) {
    var result = BigInt.zero;
    for (var i = bytes.length - 1; i >= 0; i--) {
      result = (result << 8) | BigInt.from(bytes[i]);
    }
    return result;
  }

  static Uint8List _bigIntTo16BytesLe(BigInt value) {
    final out = Uint8List(16);
    var v = value;
    final mask = BigInt.from(0xff);
    for (var i = 0; i < 16; i++) {
      out[i] = (v & mask).toInt();
      v >>= 8;
    }
    return out;
  }

  static Uint8List _poly1305Mac(Uint8List message, Uint8List oneTimeKey) {
    final rRaw = _bytesLeToBigInt(Uint8List.sublistView(oneTimeKey, 0, 16));
    final r = rRaw & _clampR;
    final s = _bytesLeToBigInt(Uint8List.sublistView(oneTimeKey, 16, 32));

    var acc = BigInt.zero;
    for (var offset = 0; offset < message.length; offset += 16) {
      final end = (offset + 16) <= message.length ? (offset + 16) : message.length;
      final blockLen = end - offset;
      final blockWithPad = Uint8List(blockLen + 1);
      blockWithPad.setRange(0, blockLen, message, offset);
      blockWithPad[blockLen] = 0x01;
      final n = _bytesLeToBigInt(blockWithPad);
      acc = ((acc + n) * r) % _poly1305Prime;
    }

    acc += s;
    return _bigIntTo16BytesLe(acc);
  }

  static Uint8List _buildAeadMacInput(Uint8List aad, Uint8List ciphertext) {
    final aadPad = (16 - (aad.length % 16)) % 16;
    final ctPad = (16 - (ciphertext.length % 16)) % 16;
    final total = aad.length + aadPad + ciphertext.length + ctPad + 16;
    final out = Uint8List(total);

    var cursor = 0;
    out.setRange(cursor, cursor + aad.length, aad);
    cursor += aad.length + aadPad;

    out.setRange(cursor, cursor + ciphertext.length, ciphertext);
    cursor += ciphertext.length + ctPad;

    final bd = ByteData.sublistView(out);
    bd.setUint64(cursor, aad.length, Endian.little);
    bd.setUint64(cursor + 8, ciphertext.length, Endian.little);
    return out;
  }
}
