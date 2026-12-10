import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:media_kit/media_kit.dart';
import 'theme/app_theme.dart';
import 'widgets/mobile_shell.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  MediaKit.ensureInitialized();
  runApp(
    const ProviderScope(
      child: UmhMobileApp(),
    ),
  );
}

class UmhMobileApp extends StatelessWidget {
  final ThemeMode themeMode;

  const UmhMobileApp({
    super.key,
    this.themeMode = ThemeMode.dark,
  });

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Universal Media Hub',
      debugShowCheckedModeBanner: false,
      theme: AppTheme.lightTheme,
      darkTheme: AppTheme.darkTheme,
      themeMode: themeMode,
      home: const MobileShell(),
    );
  }
}
