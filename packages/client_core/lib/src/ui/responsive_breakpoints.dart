import 'package:flutter/material.dart';

/// Shared adaptive viewport tiers across Universal Media Hub Flutter clients.
enum UmhLayoutTier {
  /// Phones and narrow desktop split-windows (< 600dp).
  compact,

  /// Tablets, foldables, and half-screen desktop windows (600dp .. 959dp).
  medium,

  /// Laptops, desktops, and 720p TV displays (960dp .. 1439dp).
  expanded,

  /// High-DPI desktop monitors and 1080p / 4K 10-foot displays (>= 1440dp).
  wide,
}

/// Canonical responsive sizing, overscan, and reduced-motion utilities shared
/// by UMH Desktop, Mobile, and Android TV clients.
class UmhResponsive {
  UmhResponsive._();

  static const double compactBreakpoint = 600.0;
  static const double mediumBreakpoint = 960.0;
  static const double wideBreakpoint = 1440.0;

  /// Classifies a logical viewport width into a unified UMH layout tier.
  static UmhLayoutTier tierForWidth(double width) {
    if (width < compactBreakpoint) return UmhLayoutTier.compact;
    if (width < mediumBreakpoint) return UmhLayoutTier.medium;
    if (width < wideBreakpoint) return UmhLayoutTier.expanded;
    return UmhLayoutTier.wide;
  }

  /// Resolves [UmhLayoutTier] from the enclosing [MediaQuery].
  static UmhLayoutTier tierOf(BuildContext context) {
    return tierForWidth(MediaQuery.sizeOf(context).width);
  }

  /// Computes a responsive grid tile max cross-axis extent based on width and
  /// platform context so grids fluidly adapt from 2-column phones to 6+ column
  /// widescreen displays.
  static double gridMaxExtent(double width, {bool isTv = false}) {
    if (isTv) {
      return width >= wideBreakpoint ? 240.0 : 200.0;
    }
    if (width < compactBreakpoint) return 185.0;
    if (width < mediumBreakpoint) return 205.0;
    if (width < wideBreakpoint) return 220.0;
    return 240.0;
  }

  /// Returns an adaptive horizontal padding budget respecting TV 10-foot
  /// overscan safe margins on large screens.
  static double tvHorizontalOverscan(double width) {
    return (width * 0.04).clamp(20.0, 56.0);
  }

  /// Returns an adaptive 10-foot scale factor so 720p, 1080p, and 4K displays
  /// preserve balanced card and hero proportions.
  static double tvScaleForWidth(double width) {
    if (width < 1100) return 0.84;
    if (width >= 1800) return 1.05;
    return 1.0;
  }

  /// Returns a [Duration.zero] animation duration when the OS disables
  /// animations (`prefers-reduced-motion` / Android Animator duration scale 0).
  static Duration animationDuration(BuildContext context, Duration base) {
    return MediaQuery.disableAnimationsOf(context) ? Duration.zero : base;
  }
}
