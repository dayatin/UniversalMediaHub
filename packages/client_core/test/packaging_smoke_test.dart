import 'dart:convert';
import 'dart:typed_data';
import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';

enum BinaryFormat {
  windowsPe,
  linuxElf,
  macosMachO,
  androidApkOrZip,
  debianAr,
  unknown,
}

class ReleaseArtifact {
  final String filename;
  final String sha256;
  final int sizeBytes;
  final String platform;
  final String architecture;
  final String category;

  const ReleaseArtifact({
    required this.filename,
    required this.sha256,
    required this.sizeBytes,
    required this.platform,
    required this.architecture,
    required this.category,
  });

  factory ReleaseArtifact.fromJson(Map<String, dynamic> json) {
    return ReleaseArtifact(
      filename: json['filename'] as String,
      sha256: json['sha256'] as String,
      sizeBytes: (json['size_bytes'] as num).toInt(),
      platform: json['platform'] as String,
      architecture: json['architecture'] as String,
      category: json['category'] as String,
    );
  }
}

class PackagingVerifier {
  const PackagingVerifier();

  BinaryFormat detectBinaryFormat(Uint8List headerBytes) {
    if (headerBytes.length < 4) return BinaryFormat.unknown;

    // Windows PE ('MZ' magic 0x4D 0x5A)
    if (headerBytes[0] == 0x4D && headerBytes[1] == 0x5A) {
      return BinaryFormat.windowsPe;
    }

    // Linux ELF (0x7F 'ELF')
    if (headerBytes[0] == 0x7F &&
        headerBytes[1] == 0x45 &&
        headerBytes[2] == 0x4C &&
        headerBytes[3] == 0x46) {
      return BinaryFormat.linuxElf;
    }

    // macOS Mach-O 64-bit (0xCF 0xFA 0xED 0xFE or 0xCA 0xFE 0xBA 0xBE FAT)
    if ((headerBytes[0] == 0xCF && headerBytes[1] == 0xFA && headerBytes[2] == 0xED && headerBytes[3] == 0xFE) ||
        (headerBytes[0] == 0xFE && headerBytes[1] == 0xED && headerBytes[2] == 0xFA && headerBytes[3] == 0xCF) ||
        (headerBytes[0] == 0xCA && headerBytes[1] == 0xFE && headerBytes[2] == 0xBA && headerBytes[3] == 0xBE)) {
      return BinaryFormat.macosMachO;
    }

    // Android APK / ZIP package ('PK\x03\x04')
    if (headerBytes[0] == 0x50 &&
        headerBytes[1] == 0x4B &&
        headerBytes[2] == 0x03 &&
        headerBytes[3] == 0x04) {
      return BinaryFormat.androidApkOrZip;
    }

    // Debian package ar archive ('!<arch>\n')
    if (headerBytes.length >= 7 &&
        headerBytes[0] == 0x21 &&
        headerBytes[1] == 0x3C &&
        headerBytes[2] == 0x61 &&
        headerBytes[3] == 0x72 &&
        headerBytes[4] == 0x63 &&
        headerBytes[5] == 0x68 &&
        headerBytes[6] == 0x3E) {
      return BinaryFormat.debianAr;
    }

    return BinaryFormat.unknown;
  }

  bool verifyChecksum(Uint8List fileBytes, String expectedSha256) {
    final actualHash = sha256.convert(fileBytes).toString().toLowerCase();
    return actualHash == expectedSha256.toLowerCase();
  }

  bool isIndependentlyDownloadable(String filename) {
    // Artifacts must not be double-nested archives (e.g. .zip.gz or nested useless zips)
    if (filename.endsWith('.zip.zip') || filename.endsWith('.tar.gz.zip')) {
      return false;
    }
    return true;
  }
}

void main() {
  group('Subphase 2.6.8: Cross-Platform Packaging Smoke Tests & Verifications', () {
    const verifier = PackagingVerifier();

    test('Detects PE, ELF, Mach-O, APK, and Deb binary signatures accurately', () {
      final peHeader = Uint8List.fromList([0x4D, 0x5A, 0x90, 0x00]);
      expect(verifier.detectBinaryFormat(peHeader), equals(BinaryFormat.windowsPe));

      final elfHeader = Uint8List.fromList([0x7F, 0x45, 0x4C, 0x46]);
      expect(verifier.detectBinaryFormat(elfHeader), equals(BinaryFormat.linuxElf));

      final machOHeader = Uint8List.fromList([0xCF, 0xFA, 0xED, 0xFE]);
      expect(verifier.detectBinaryFormat(machOHeader), equals(BinaryFormat.macosMachO));

      final apkHeader = Uint8List.fromList([0x50, 0x4B, 0x03, 0x04]);
      expect(verifier.detectBinaryFormat(apkHeader), equals(BinaryFormat.androidApkOrZip));

      final debHeader = Uint8List.fromList([0x21, 0x3C, 0x61, 0x72, 0x63, 0x68, 0x3E, 0x0A]);
      expect(verifier.detectBinaryFormat(debHeader), equals(BinaryFormat.debianAr));
    });

    test('Validates SHA-256 checksum computation against manifest entries', () {
      final payload = utf8.encode('Universal Media Hub Production Payload');
      final expectedSha256 = sha256.convert(payload).toString();

      final isValid = verifier.verifyChecksum(Uint8List.fromList(payload), expectedSha256);
      expect(isValid, isTrue);

      final isCorrupted = verifier.verifyChecksum(
        Uint8List.fromList(payload),
        '0000000000000000000000000000000000000000000000000000000000000000',
      );
      expect(isCorrupted, isFalse);
    });

    test('Parses release manifest schema and verifies all target platforms', () {
      final manifestJson = json.encode({
        'version': '1.0.0',
        'generated_at_utc': '2026-11-30T12:00:00Z',
        'artifacts': [
          {
            'filename': 'umh-desktop-windows-x64.exe',
            'sha256': 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
            'size_bytes': 45000000,
            'platform': 'windows',
            'architecture': 'x86_64',
            'category': 'desktop',
          },
          {
            'filename': 'umh-mobile-arm64.apk',
            'sha256': 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
            'size_bytes': 32000000,
            'platform': 'android',
            'architecture': 'arm64',
            'category': 'mobile',
          },
          {
            'filename': 'umh-tv-leanback.apk',
            'sha256': 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
            'size_bytes': 28000000,
            'platform': 'android-tv',
            'architecture': 'universal',
            'category': 'tv',
          },
          {
            'filename': 'umh-desktop-macos.dmg',
            'sha256': 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
            'size_bytes': 52000000,
            'platform': 'macos',
            'architecture': 'universal',
            'category': 'desktop',
          },
          {
            'filename': 'umh-host-linux-x86_64',
            'sha256': 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
            'size_bytes': 18000000,
            'platform': 'linux',
            'architecture': 'x86_64',
            'category': 'backend',
          },
        ]
      });

      final parsed = json.decode(manifestJson) as Map<String, dynamic>;
      final rawArtifacts = parsed['artifacts'] as List<dynamic>;
      final artifacts = rawArtifacts.map((a) => ReleaseArtifact.fromJson(a as Map<String, dynamic>)).toList();

      expect(artifacts.length, equals(5));
      expect(artifacts.any((a) => a.platform == 'windows'), isTrue);
      expect(artifacts.any((a) => a.platform == 'android'), isTrue);
      expect(artifacts.any((a) => a.platform == 'android-tv'), isTrue);
      expect(artifacts.any((a) => a.platform == 'macos'), isTrue);
      expect(artifacts.any((a) => a.platform == 'linux'), isTrue);

      for (final a in artifacts) {
        expect(verifier.isIndependentlyDownloadable(a.filename), isTrue);
      }
    });
  });
}
