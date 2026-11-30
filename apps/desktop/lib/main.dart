import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'theme/desktop_theme.dart';
import 'widgets/desktop_shell.dart';

void main() {
  runApp(
    const ProviderScope(
      child: UmhDesktopApp(),
    ),
  );
}

class UmhDesktopApp extends StatelessWidget {
  const UmhDesktopApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Universal Media Hub',
      debugShowCheckedModeBanner: false,
      theme: DesktopTheme.darkTheme,
      home: const DesktopShell(),
    );
  }
}
