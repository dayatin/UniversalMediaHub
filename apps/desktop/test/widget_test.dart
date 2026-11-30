import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:desktop/main.dart';
import 'package:desktop/widgets/desktop_shell.dart';
import 'package:desktop/widgets/custom_titlebar.dart';
import 'package:desktop/widgets/desktop_sidebar.dart';

void main() {
  testWidgets('UmhDesktopApp renders CustomTitlebar and DesktopSidebar', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhDesktopApp(),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byType(DesktopShell), findsOneWidget);
    expect(find.byType(CustomTitlebar), findsOneWidget);
    expect(find.text('Universal Media Hub'), findsOneWidget);
    expect(find.text('Direct LAN'), findsOneWidget);

    expect(find.byType(DesktopSidebar), findsOneWidget);
    expect(find.text('Media Library'), findsWidgets);
    expect(find.text('Remote Files'), findsOneWidget);
    expect(find.text('Storage Studio'), findsOneWidget);
    expect(find.text('Settings'), findsOneWidget);
  });

  testWidgets('UmhDesktopApp switches desktop views on sidebar click', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhDesktopApp(),
      ),
    );
    await tester.pumpAndSettle();

    // Click Remote Files
    await tester.tap(find.text('Remote Files'));
    await tester.pumpAndSettle();
    expect(find.byTooltip('Go to parent directory'), findsOneWidget);

    // Click Storage Studio
    await tester.tap(find.text('Storage Studio'));
    await tester.pumpAndSettle();
    expect(find.text('Enrolled Storage Roots'), findsOneWidget);

    // Click Settings
    await tester.tap(find.text('Settings'));
    await tester.pumpAndSettle();
    expect(find.text('Settings & Network Diagnostics'), findsOneWidget);
    expect(find.text('Desktop Keyboard Shortcuts'), findsOneWidget);
  });

  testWidgets('DesktopSidebar toggles expansion on button tap', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhDesktopApp(),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byTooltip('Collapse Sidebar'), findsOneWidget);
    await tester.tap(find.byTooltip('Collapse Sidebar'));
    await tester.pumpAndSettle();

    expect(find.byTooltip('Expand Sidebar'), findsOneWidget);
  });
}
