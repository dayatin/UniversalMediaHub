import 'package:client_core/client_core.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('Subphase 6.1.2: UmhDeviceMeshPanel (Desktop/Mobile & 10-foot TV D-pad mode)', () {
    testWidgets('renders mesh status, Pair button, and Add Folder in Desktop/Mobile mode', (tester) async {
      await tester.pumpWidget(
        const ProviderScope(
          child: MaterialApp(
            home: Scaffold(
              body: UmhDeviceMeshPanel(
                accentColor: Colors.amber,
                surfaceColor: Color(0xFF141923),
              ),
            ),
          ),
        ),
      );

      expect(find.text('Universal Device Mesh'), findsOneWidget);
      expect(find.text('Pair / Connect Hub'), findsOneWidget);
      expect(find.text('Add Folder / Drive'), findsOneWidget);
    });

    testWidgets('hides desktop folder picker in 10-foot TV D-pad mode', (tester) async {
      await tester.pumpWidget(
        const ProviderScope(
          child: MaterialApp(
            home: Scaffold(
              body: UmhDeviceMeshPanel(
                accentColor: Colors.amber,
                surfaceColor: Color(0xFF141923),
                isTvMode: true,
              ),
            ),
          ),
        ),
      );

      expect(find.text('Universal Device Mesh'), findsOneWidget);
      expect(find.text('Pair / Connect Hub'), findsOneWidget);
      expect(find.text('Add Folder / Drive'), findsNothing);
    });
  });
}
