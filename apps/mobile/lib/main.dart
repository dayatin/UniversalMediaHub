import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'theme/app_theme.dart';
import 'widgets/mobile_shell.dart';

void main() {
  runApp(
    const ProviderScope(
      child: UmhMobileApp(),
    ),
  );
}

class UmhMobileApp extends StatelessWidget {
  const UmhMobileApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Universal Media Hub',
      debugShowCheckedModeBanner: false,
      theme: AppTheme.darkTheme,
      home: const MobileShell(),
    );
  }
}
