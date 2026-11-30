import 'dart:math';
import 'dart:typed_data';
import 'package:crypto/crypto.dart';

class EncryptedContainerException implements Exception {
  final String message;
  const EncryptedContainerException(this.message);
  @override
  String toString() => 'EncryptedContainerException: $message';
}

class EncryptedMediaContainer {
  static const List<int> magicHeader = [0x55, 0x4D, 0x48, 0x5F, 0x45, 0x4E, 0x43, 0x31]; // 'UMH_ENC1'
  static const int version = 1;
  static const int nonceLength = 16;
  static const int tagLength = 32; // SHA-256 HMAC

  /// Encrypts plain data into an authenticated offline container per NFR-SEC-002.
  static Uint8List pack(Uint8List plainBytes, Uint8List key) {
    if (key.length != 32) {
      throw const EncryptedContainerException('Encryption key must be exactly 32 bytes (256-bit)');
    }

    // Generate random 16-byte Nonce
    final rng = Random.secure();
    final nonce = Uint8List(nonceLength);
    for (int i = 0; i < nonceLength; i++) {
      nonce[i] = rng.nextInt(256);
    }

    // Stream keystream derivation via HMAC-SHA256 counter mode
    final ciphertext = _applyKeystream(plainBytes, key, nonce);

    // Compute HMAC-SHA256 over magic + version + nonce + ciphertext
    final header = Uint8List.fromList([...magicHeader, version, ...nonce]);
    final hmac = Hmac(sha256, key);
    final tag = hmac.convert([...header, ...ciphertext]).bytes;

    final result = BytesBuilder(copy: false)
      ..add(header)
      ..add(ciphertext)
      ..add(tag);

    return result.toBytes();
  }

  /// Verifies HMAC tag and decrypts container bytes.
  static Uint8List unpack(Uint8List containerBytes, Uint8List key) {
    if (key.length != 32) {
      throw const EncryptedContainerException('Decryption key must be exactly 32 bytes (256-bit)');
    }

    final minLength = magicHeader.length + 1 + nonceLength + tagLength;
    if (containerBytes.length < minLength) {
      throw const EncryptedContainerException('Container is too short to be valid');
    }

    // Verify magic
    for (int i = 0; i < magicHeader.length; i++) {
      if (containerBytes[i] != magicHeader[i]) {
        throw const EncryptedContainerException('Invalid container magic header');
      }
    }

    final readVersion = containerBytes[magicHeader.length];
    if (readVersion != version) {
      throw EncryptedContainerException('Unsupported container version: $readVersion');
    }

    final nonceStart = magicHeader.length + 1;
    final nonce = containerBytes.sublist(nonceStart, nonceStart + nonceLength);

    final ciphertextStart = nonceStart + nonceLength;
    final ciphertextEnd = containerBytes.length - tagLength;
    final ciphertext = containerBytes.sublist(ciphertextStart, ciphertextEnd);
    final receivedTag = containerBytes.sublist(ciphertextEnd);

    // Verify HMAC
    final header = containerBytes.sublist(0, ciphertextStart);
    final hmac = Hmac(sha256, key);
    final expectedTag = hmac.convert([...header, ...ciphertext]).bytes;

    if (!_constantTimeEquals(receivedTag, expectedTag)) {
      throw const EncryptedContainerException('HMAC tag verification failed: corrupted or tampered data');
    }

    return _applyKeystream(ciphertext, key, nonce);
  }

  static Uint8List _applyKeystream(Uint8List data, Uint8List key, Uint8List nonce) {
    final output = Uint8List(data.length);
    final hmac = Hmac(sha256, key);

    int blockIndex = 0;
    int processed = 0;

    while (processed < data.length) {
      final counterBytes = Uint8List(4);
      ByteData.view(counterBytes.buffer).setUint32(0, blockIndex, Endian.big);
      final blockKey = hmac.convert([...nonce, ...counterBytes]).bytes;

      final blockSize = (data.length - processed).clamp(0, 32);
      for (int i = 0; i < blockSize; i++) {
        output[processed + i] = data[processed + i] ^ blockKey[i];
      }

      processed += blockSize;
      blockIndex++;
    }

    return output;
  }

  static bool _constantTimeEquals(List<int> a, List<int> b) {
    if (a.length != b.length) return false;
    int result = 0;
    for (int i = 0; i < a.length; i++) {
      result |= a[i] ^ b[i];
    }
    return result == 0;
  }

  static Uint8List generateKey() {
    final rng = Random.secure();
    final key = Uint8List(32);
    for (int i = 0; i < 32; i++) {
      key[i] = rng.nextInt(256);
    }
    return key;
  }

  static String keyToHex(Uint8List key) {
    return key.map((b) => b.toRadixString(16).padLeft(2, '0')).join();
  }

  static Uint8List hexToKey(String hex) {
    final result = Uint8List(hex.length ~/ 2);
    for (int i = 0; i < hex.length; i += 2) {
      result[i ~/ 2] = int.parse(hex.substring(i, i + 2), radix: 16);
    }
    return result;
  }
}
