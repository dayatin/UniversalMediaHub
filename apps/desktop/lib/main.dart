import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:media_kit/media_kit.dart';
import 'theme/desktop_theme.dart';
import 'widgets/desktop_shell.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  MediaKit.ensureInitialized();
  runApp(
    const ProviderScope(
      child: UmhDesktopApp(),
    ),
  );
}

class UmhDesktopApp extends StatelessWidget {
  final ThemeMode themeMode;

  const UmhDesktopApp({
    super.key,
    this.themeMode = ThemeMode.dark,
  });

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Universal Media Hub',
      debugShowCheckedModeBanner: false,
      theme: DesktopTheme.lightTheme,
      darkTheme: DesktopTheme.darkTheme,
      themeMode: themeMode,
      home: const DesktopShell(),
    );
  }
}
