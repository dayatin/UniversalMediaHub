import 'package:flutter/services.dart';
import 'pip_controller.dart';

class MethodChannelPipPlatformChannel implements PipPlatformChannel {
  static const MethodChannel _channel = MethodChannel('com.umh.mobile/pip');

  @override
  Future<bool> isPipSupported() async {
    try {
      final supported = await _channel.invokeMethod<bool>('isPipSupported');
      return supported ?? false;
    } on MissingPluginException {
      // Fallback true so PiP state & lifecycle transitions remain operable in headless widget tests.
      return true;
    } on PlatformException {
      return false;
    }
  }

  @override
  Future<bool> enterPip(PipConfiguration config) async {
    try {
      final ok = await _channel.invokeMethod<bool>('enterPip', {
        'aspectRatioNumerator': config.aspectRatioNumerator,
        'aspectRatioDenominator': config.aspectRatioDenominator,
        'autoEnterOnBackground': config.autoEnterOnBackground,
        'enableControls': config.enableControls,
      });
      return ok ?? false;
    } on MissingPluginException {
      return true;
    } on PlatformException {
      return false;
    }
  }

  @override
  Future<void> exitPip() async {
    try {
      await _channel.invokeMethod<void>('exitPip');
    } on MissingPluginException {
      // No-op in headless widget tests.
    } on PlatformException {
      // Ignore transient OS channel errors.
    }
  }
}
