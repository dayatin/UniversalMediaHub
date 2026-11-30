import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'theme/tv_theme.dart';
import 'screens/tv_home_screen.dart';

void main() {
  runApp(
    const ProviderScope(
      child: UmhTvApp(),
    ),
  );
}

class UmhTvApp extends StatelessWidget {
  const UmhTvApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Universal Media Hub TV',
      debugShowCheckedModeBanner: false,
      theme: TvTheme.darkTheme,
      home: const TvHomeScreen(),
    );
  }
}
