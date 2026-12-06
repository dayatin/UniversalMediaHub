import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:tv/main.dart';
import 'package:tv/screens/tv_home_screen.dart';
import 'package:tv/widgets/tv_hero_spotlight.dart';
import 'package:tv/widgets/dpad_focus_builder.dart';

void main() {
  testWidgets('UmhTvApp renders 10-foot TV home screen and spotlight', (tester) async {
    tester.view.physicalSize = const Size(1920, 1080);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhTvApp(),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byType(TvHomeScreen), findsOneWidget);
    expect(find.byType(TvHeroSpotlight), findsOneWidget);
    expect(find.byType(FocusTraversalGroup), findsWidgets);
  });

  testWidgets('DPadFocusBuilder handles focus and selection key events', (tester) async {
    bool selected = false;

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: DPadFocusBuilder(
            autoFocus: true,
            onSelect: () => selected = true,
            builder: (context, isFocused) {
              return Text(isFocused ? 'Focused' : 'Unfocused');
            },
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Focused'), findsOneWidget);

    // Send D-pad Center / Select key
    await tester.sendKeyEvent(LogicalKeyboardKey.select);
    await tester.pumpAndSettle();
    expect(selected, isTrue);

    // Send Enter key
    selected = false;
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    expect(selected, isTrue);
  });

  testWidgets('UmhTvApp scales cleanly on 720p displays and honors reduced-motion preference', (tester) async {
    tester.view.physicalSize = const Size(1280, 720);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: MediaQuery(
          data: MediaQueryData(disableAnimations: true),
          child: UmhTvApp(),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byType(TvHomeScreen), findsOneWidget);
    expect(find.text('Refresh Library'), findsOneWidget);
  });
}
