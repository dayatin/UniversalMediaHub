import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../providers/providers.dart';

class DesktopWindowState {
  final bool isMaximized;
  final bool isFullscreen;
  final bool isMinimizedToTray;
  final bool minimizeToTrayOnClose;
  final String? lastAction;

  const DesktopWindowState({
    this.isMaximized = false,
    this.isFullscreen = false,
    this.isMinimizedToTray = false,
    this.minimizeToTrayOnClose = true,
    this.lastAction,
  });

  DesktopWindowState copyWith({
    bool? isMaximized,
    bool? isFullscreen,
    bool? isMinimizedToTray,
    bool? minimizeToTrayOnClose,
    String? lastAction,
  }) {
    return DesktopWindowState(
      isMaximized: isMaximized ?? this.isMaximized,
      isFullscreen: isFullscreen ?? this.isFullscreen,
      isMinimizedToTray: isMinimizedToTray ?? this.isMinimizedToTray,
      minimizeToTrayOnClose: minimizeToTrayOnClose ?? this.minimizeToTrayOnClose,
      lastAction: lastAction ?? this.lastAction,
    );
  }
}

abstract class DesktopWindowTrayBridge {
  Future<void> minimize();
  Future<void> toggleMaximize(bool maximized);
  Future<void> setFullscreen(bool fullscreen);
  Future<void> hideToTray();
  Future<void> showFromTray();
  Future<void> requestQuit();
}

class MethodChannelDesktopWindowTrayBridge implements DesktopWindowTrayBridge {
  static const MethodChannel _channel = MethodChannel('com.umh.desktop/window_tray');

  Future<void> _invoke(String method, [Map<String, dynamic>? args]) async {
    try {
      await _channel.invokeMethod<void>(method, args);
    } on MissingPluginException {
      // Headless unit/widget test runner or platform without native tray channel.
    } on PlatformException {
      // Preserve UI responsiveness even if OS tray backend rejects a transition.
    }
  }

  @override
  Future<void> minimize() => _invoke('minimize');

  @override
  Future<void> toggleMaximize(bool maximized) =>
      _invoke(maximized ? 'maximize' : 'unmaximize');

  @override
  Future<void> setFullscreen(bool fullscreen) =>
      _invoke('setFullscreen', {'fullscreen': fullscreen});

  @override
  Future<void> hideToTray() => _invoke('hideToTray');

  @override
  Future<void> showFromTray() => _invoke('showFromTray');

  @override
  Future<void> requestQuit() async {
    await _invoke('quit');
    await SystemNavigator.pop();
  }
}

class DesktopWindowTrayNotifier extends Notifier<DesktopWindowState> {
  DesktopWindowTrayBridge get _bridge => ref.read(desktopWindowTrayBridgeProvider);

  @override
  DesktopWindowState build() => const DesktopWindowState();

  Future<void> minimizeWindow() async {
    state = state.copyWith(lastAction: 'Minimized to taskbar');
    await _bridge.minimize();
  }

  Future<void> toggleMaximize() async {
    final next = !state.isMaximized;
    state = state.copyWith(
      isMaximized: next,
      lastAction: next ? 'Maximized window' : 'Restored window',
    );
    await _bridge.toggleMaximize(next);
  }

  Future<void> toggleFullscreen() async {
    final next = !state.isFullscreen;
    state = state.copyWith(
      isFullscreen: next,
      lastAction: next ? 'Entered fullscreen' : 'Exited fullscreen',
    );
    await _bridge.setFullscreen(next);
  }

  Future<void> minimizeToTray() async {
    state = state.copyWith(
      isMinimizedToTray: true,
      lastAction: 'Hidden to system tray',
    );
    await _bridge.hideToTray();
  }

  Future<void> restoreFromTray() async {
    state = state.copyWith(
      isMinimizedToTray: false,
      lastAction: 'Restored from system tray',
    );
    await _bridge.showFromTray();
  }

  void setMinimizeToTrayOnClose(bool value) {
    state = state.copyWith(minimizeToTrayOnClose: value);
  }

  Future<void> handleClosePressed() async {
    if (state.minimizeToTrayOnClose) {
      await minimizeToTray();
    } else {
      await quitApplication();
    }
  }

  Future<void> quitApplication() async {
    state = state.copyWith(lastAction: 'Exiting hub client');
    await _bridge.requestQuit();
  }
}
