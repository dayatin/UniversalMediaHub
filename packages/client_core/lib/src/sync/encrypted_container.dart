import 'dart:math';
import 'dart:typed_data';
import 'package:crypto/crypto.dart';
import 'chacha20_poly1305.dart';

class EncryptedContainerException implements Exception {
  final String message;
  const EncryptedContainerException(this.message);
  @override
  String toString() => 'EncryptedContainerException: $message';
}

/// Authenticated offline media container format (`NFR-SEC-002` / `umh-crypto` ChaCha20-Poly1305).
///
/// - `UMH_ENC2` (v2, default): RFC 8439 ChaCha20-Poly1305 AEAD (`12`-byte nonce, `16`-byte tag, AAD = header).
/// - `UMH_ENC1` (v1, legacy read-only compatibility): HMAC-SHA256 CTR + HMAC-SHA256 tag.
class EncryptedMediaContainer {
  static const List<int> magicHeaderV1 = [0x55, 0x4D, 0x48, 0x5F, 0x45, 0x4E, 0x43, 0x31]; // 'UMH_ENC1'
  static const List<int> magicHeader = [0x55, 0x4D, 0x48, 0x5F, 0x45, 0x4E, 0x43, 0x32]; // 'UMH_ENC2'
  static const int version = 2;
  static const int v1Version = 1;
  static const int nonceLength = 12;
  static const int v1NonceLength = 16;
  static const int tagLength = 16;
  static const int v1TagLength = 32;

  /// Encrypts plain data into an authenticated RFC 8439 ChaCha20-Poly1305 offline container (`UMH_ENC2`).
  static Uint8List pack(Uint8List plainBytes, Uint8List key) {
    if (key.length != 32) {
      throw const EncryptedContainerException('Encryption key must be exactly 32 bytes (256-bit)');
    }

    final rng = Random.secure();
    final nonce = Uint8List(nonceLength);
    for (int i = 0; i < nonceLength; i++) {
      nonce[i] = rng.nextInt(256);
    }

    final header = Uint8List.fromList([...magicHeader, version, ...nonce]);
    final ciphertextWithTag = ChaCha20Poly1305Cipher.encrypt(
      key: key,
      nonce: nonce,
      plaintext: plainBytes,
      aad: header,
    );

    final result = BytesBuilder(copy: false)
      ..add(header)
      ..add(ciphertextWithTag);

    return result.toBytes();
  }

  /// Verifies authentication tag and decrypts `UMH_ENC2` (ChaCha20-Poly1305) or legacy `UMH_ENC1` containers.
  static Uint8List unpack(Uint8List containerBytes, Uint8List key) {
    if (key.length != 32) {
      throw const EncryptedContainerException('Decryption key must be exactly 32 bytes (256-bit)');
    }

    if (containerBytes.length < 9) {
      throw const EncryptedContainerException('Container is too short to be valid');
    }

    if (_matchesMagic(containerBytes, magicHeader)) {
      return _unpackV2(containerBytes, key);
    }
    if (_matchesMagic(containerBytes, magicHeaderV1)) {
      return _unpackV1(containerBytes, key);
    }

    throw const EncryptedContainerException('Invalid container magic header');
  }

  static bool _matchesMagic(Uint8List bytes, List<int> expected) {
    if (bytes.length < expected.length) return false;
    for (int i = 0; i < expected.length; i++) {
      if (bytes[i] != expected[i]) return false;
    }
    return true;
  }

  static Uint8List _unpackV2(Uint8List containerBytes, Uint8List key) {
    const minLength = 8 + 1 + nonceLength + tagLength;
    if (containerBytes.length < minLength) {
      throw const EncryptedContainerException('Container is too short to be valid');
    }

    final readVersion = containerBytes[8];
    if (readVersion != version) {
      throw EncryptedContainerException('Unsupported container version: $readVersion');
    }

    const nonceStart = 9;
    final nonce = Uint8List.sublistView(containerBytes, nonceStart, nonceStart + nonceLength);
    final header = Uint8List.sublistView(containerBytes, 0, nonceStart + nonceLength);
    final ciphertextWithTag = Uint8List.sublistView(containerBytes, nonceStart + nonceLength);

    final plain = ChaCha20Poly1305Cipher.decrypt(
      key: key,
      nonce: nonce,
      ciphertextWithTag: ciphertextWithTag,
      aad: header,
    );
    if (plain == null) {
      throw const EncryptedContainerException(
        'Poly1305 AEAD tag verification failed: corrupted or tampered data',
      );
    }
    return plain;
  }

  static Uint8List _unpackV1(Uint8List containerBytes, Uint8List key) {
    const minLength = 8 + 1 + v1NonceLength + v1TagLength;
    if (containerBytes.length < minLength) {
      throw const EncryptedContainerException('Container is too short to be valid');
    }

    final readVersion = containerBytes[8];
    if (readVersion != v1Version) {
      throw EncryptedContainerException('Unsupported container version: $readVersion');
    }

    const nonceStart = 9;
    final nonce = containerBytes.sublist(nonceStart, nonceStart + v1NonceLength);
    const ciphertextStart = nonceStart + v1NonceLength;
    final ciphertextEnd = containerBytes.length - v1TagLength;
    final ciphertext = containerBytes.sublist(ciphertextStart, ciphertextEnd);
    final receivedTag = containerBytes.sublist(ciphertextEnd);

    final header = containerBytes.sublist(0, ciphertextStart);
    final hmac = Hmac(sha256, key);
    final expectedTag = hmac.convert([...header, ...ciphertext]).bytes;

    if (!_constantTimeEquals(receivedTag, expectedTag)) {
      throw const EncryptedContainerException('HMAC tag verification failed: corrupted or tampered data');
    }

    return _applyV1Keystream(ciphertext, key, nonce);
  }

  static Uint8List _applyV1Keystream(Uint8List data, Uint8List key, Uint8List nonce) {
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

  /// Generates a cryptographically secure 256-bit symmetric encryption key.
  static Uint8List generateKey() {
    final rng = Random.secure();
    return Uint8List.fromList(List.generate(32, (_) => rng.nextInt(256)));
  }

  static String keyToHex(Uint8List key) {
    return key.map((b) => b.toRadixString(16).padLeft(2, '0')).join();
  }

  static Uint8List hexToKey(String hex) {
    if (hex.length != 64) {
      throw const EncryptedContainerException('Invalid hex key length: expected 64 hex characters');
    }
    final result = Uint8List(32);
    for (int i = 0; i < 32; i++) {
      result[i] = int.parse(hex.substring(i * 2, i * 2 + 2), radix: 16);
    }
    return result;
  }
}
