import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:client_core/client_core.dart';

void main() {
  group('UmhResponsive breakpoints & accessibility helpers', () {
    test('classifies layout tiers accurately across breakpoints', () {
      expect(UmhResponsive.tierForWidth(375), UmhLayoutTier.compact);
      expect(UmhResponsive.tierForWidth(599), UmhLayoutTier.compact);
      expect(UmhResponsive.tierForWidth(600), UmhLayoutTier.medium);
      expect(UmhResponsive.tierForWidth(959), UmhLayoutTier.medium);
      expect(UmhResponsive.tierForWidth(960), UmhLayoutTier.expanded);
      expect(UmhResponsive.tierForWidth(1439), UmhLayoutTier.expanded);
      expect(UmhResponsive.tierForWidth(1440), UmhLayoutTier.wide);
      expect(UmhResponsive.tierForWidth(1920), UmhLayoutTier.wide);
    });

    test('computes bounded grid extents, TV overscan, and 720p/1080p/4K scale', () {
      expect(UmhResponsive.gridMaxExtent(375), 185.0);
      expect(UmhResponsive.gridMaxExtent(800), 205.0);
      expect(UmhResponsive.gridMaxExtent(1280), 220.0);
      expect(UmhResponsive.gridMaxExtent(1920, isTv: true), 240.0);
      expect(UmhResponsive.gridMaxExtent(1280, isTv: true), 200.0);

      expect(UmhResponsive.tvHorizontalOverscan(1280), 51.2);
      expect(UmhResponsive.tvHorizontalOverscan(400), 20.0);
      expect(UmhResponsive.tvHorizontalOverscan(3840), 56.0);

      expect(UmhResponsive.tvScaleForWidth(960), 0.84);
      expect(UmhResponsive.tvScaleForWidth(1280), 1.0);
      expect(UmhResponsive.tvScaleForWidth(1920), 1.05);
    });

    testWidgets('animationDuration respects OS disableAnimations preference', (tester) async {
      Duration? normalDuration;
      Duration? reducedDuration;

      await tester.pumpWidget(
        MediaQuery(
          data: const MediaQueryData(disableAnimations: false),
          child: Builder(
            builder: (context) {
              normalDuration =
                  UmhResponsive.animationDuration(context, const Duration(milliseconds: 200));
              return const SizedBox.shrink();
            },
          ),
        ),
      );
      expect(normalDuration, const Duration(milliseconds: 200));

      await tester.pumpWidget(
        MediaQuery(
          data: const MediaQueryData(disableAnimations: true),
          child: Builder(
            builder: (context) {
              reducedDuration =
                  UmhResponsive.animationDuration(context, const Duration(milliseconds: 200));
              return const SizedBox.shrink();
            },
          ),
        ),
      );
      expect(reducedDuration, Duration.zero);
    });
  });
}
