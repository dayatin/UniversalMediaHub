import 'dart:async';

enum PipStatus {
  disabled,
  available,
  entering,
  active,
  exited;

  bool get isActive => this == PipStatus.active || this == PipStatus.entering;
}

class PipConfiguration {
  final int aspectRatioNumerator;
  final int aspectRatioDenominator;
  final bool autoEnterOnBackground;
  final bool enableControls;

  const PipConfiguration({
    this.aspectRatioNumerator = 16,
    this.aspectRatioDenominator = 9,
    this.autoEnterOnBackground = true,
    this.enableControls = true,
  });

  double get aspectRatio => aspectRatioNumerator / aspectRatioDenominator;
}

abstract class PipPlatformChannel {
  Future<bool> isPipSupported();
  Future<bool> enterPip(PipConfiguration config);
  Future<void> exitPip();
}

class SimulatedPipPlatformChannel implements PipPlatformChannel {
  bool supported = true;
  bool isInPip = false;

  @override
  Future<bool> isPipSupported() async => supported;

  @override
  Future<bool> enterPip(PipConfiguration config) async {
    if (!supported) return false;
    isInPip = true;
    return true;
  }

  @override
  Future<void> exitPip() async {
    isInPip = false;
  }
}

class PipController {
  final PipPlatformChannel channel;
  PipStatus _status = PipStatus.available;
  PipConfiguration _configuration = const PipConfiguration();

  final StreamController<PipStatus> _statusController = StreamController<PipStatus>.broadcast();
  void Function()? onPipPlay;
  void Function()? onPipPause;
  void Function(int seconds)? onPipSkip;

  PipController({PipPlatformChannel? channel})
      : channel = channel ?? SimulatedPipPlatformChannel();

  PipStatus get status => _status;
  PipConfiguration get configuration => _configuration;
  Stream<PipStatus> get statusStream => _statusController.stream;

  Future<bool> isSupported() => channel.isPipSupported();

  void configure(PipConfiguration config) {
    _configuration = config;
  }

  Future<bool> enterPip({
    int? aspectRatioNumerator,
    int? aspectRatioDenominator,
  }) async {
    final isSupp = await isSupported();
    if (!isSupp) {
      _setStatus(PipStatus.disabled);
      return false;
    }

    _setStatus(PipStatus.entering);

    final config = PipConfiguration(
      aspectRatioNumerator: aspectRatioNumerator ?? _configuration.aspectRatioNumerator,
      aspectRatioDenominator: aspectRatioDenominator ?? _configuration.aspectRatioDenominator,
      autoEnterOnBackground: _configuration.autoEnterOnBackground,
      enableControls: _configuration.enableControls,
    );

    final success = await channel.enterPip(config);
    if (success) {
      _setStatus(PipStatus.active);
      return true;
    } else {
      _setStatus(PipStatus.available);
      return false;
    }
  }

  Future<void> exitPip() async {
    if (_status.isActive) {
      await channel.exitPip();
      _setStatus(PipStatus.exited);
      _setStatus(PipStatus.available);
    }
  }

  // Handle OS lifecycle transition
  void onAppPaused({required bool isVideoPlaying}) {
    if (_configuration.autoEnterOnBackground && isVideoPlaying && !_status.isActive) {
      enterPip();
    }
  }

  // Handle PiP action buttons dispatched from OS window
  void handlePipAction(String action, [dynamic param]) {
    switch (action.toLowerCase()) {
      case 'play':
        onPipPlay?.call();
        break;
      case 'pause':
        onPipPause?.call();
        break;
      case 'skip':
        final sec = param is int ? param : 10;
        onPipSkip?.call(sec);
        break;
    }
  }

  void _setStatus(PipStatus s) {
    _status = s;
    _statusController.add(s);
  }

  void dispose() {
    _statusController.close();
  }
}
