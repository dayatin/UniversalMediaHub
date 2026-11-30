import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';

void main() {
  group('PlatformMediaTransport', () {
    test('Updates now-playing metadata correctly', () async {
      final transport = PlatformMediaTransport();
      await transport.initialize();
      expect(transport.currentMetadata, isNull);

      final metadata = NowPlayingMetadata(
        title: 'Cyberpunk Odyssey',
        artist: 'UMH Originals',
        album: 'Season 1',
        durationSeconds: 3600,
        positionSeconds: 120,
        isPlaying: true,
      );

      await transport.updateMetadata(metadata);
      expect(transport.currentMetadata, isNotNull);
      expect(transport.currentMetadata!.title, equals('Cyberpunk Odyssey'));
      expect(transport.currentMetadata!.positionSeconds, equals(120));

      await transport.clear();
      expect(transport.currentMetadata, isNull);
    });

    test('Registers command handler and receives simulated OS commands', () {
      final transport = PlatformMediaTransport();

      MediaTransportCommand? receivedCommand;
      dynamic receivedArgument;

      transport.registerCommandHandler((command, argument) {
        receivedCommand = command;
        receivedArgument = argument;
      });

      transport.simulateOsCommand(MediaTransportCommand.seek, 500);
      expect(receivedCommand, equals(MediaTransportCommand.seek));
      expect(receivedArgument, equals(500));

      transport.simulateOsCommand(MediaTransportCommand.pause);
      expect(receivedCommand, equals(MediaTransportCommand.pause));

      transport.unregisterCommandHandler();
    });
  });

  group('ProfileSwitcherController', () {
    test('Switches to open profile directly without PIN prompt', () async {
      final container = ProviderContainer();
      final authNotifier = container.read(authNotifierProvider.notifier);
      final controller = ProfileSwitcherController(authNotifier: authNotifier);

      final openProfile = Profile(
        id: 'prof-open',
        accountId: 'acc-1',
        name: 'Guest Profile',
        isKids: false,
        maxAgeRating: 18,
        hasPin: false,
        createdAt: DateTime(2026, 1, 1),
      );

      // Attempt select
      await controller.selectProfile(openProfile);
      expect(controller.state.isPromptingPin, isFalse);

      controller.dispose();
      container.dispose();
    });

    test('Prompts for PIN when target profile has PIN protection', () async {
      final container = ProviderContainer();
      final authNotifier = container.read(authNotifierProvider.notifier);
      final controller = ProfileSwitcherController(authNotifier: authNotifier);

      final protectedProfile = Profile(
        id: 'prof-pin',
        accountId: 'acc-1',
        name: 'Parent Profile',
        isKids: false,
        maxAgeRating: 18,
        hasPin: true,
        createdAt: DateTime(2026, 1, 1),
      );

      final immediateSuccess = await controller.selectProfile(protectedProfile);
      expect(immediateSuccess, isFalse);
      expect(controller.state.isPromptingPin, isTrue);
      expect(controller.state.targetProfile?.name, equals('Parent Profile'));

      // Validate invalid PIN format
      final invalidFormat = await controller.submitPin('abc');
      expect(invalidFormat, isFalse);
      expect(controller.state.errorMessage, contains('4 and 6 numeric digits'));

      // Cancel prompt
      controller.cancelPinPrompt();
      expect(controller.state.isPromptingPin, isFalse);
      expect(controller.state.targetProfile, isNull);

      controller.dispose();
      container.dispose();
    });
  });
}
