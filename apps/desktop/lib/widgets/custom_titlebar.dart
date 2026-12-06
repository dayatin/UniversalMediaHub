import 'package:flutter/material.dart';
import 'package:client_core/client_core.dart';
import '../theme/desktop_theme.dart';

class CustomTitlebar extends StatelessWidget {
  final ConnectionTier currentTier;
  final VoidCallback? onMinimize;
  final VoidCallback? onMaximize;
  final VoidCallback? onClose;

  const CustomTitlebar({
    super.key,
    this.currentTier = ConnectionTier.directLan,
    this.onMinimize,
    this.onMaximize,
    this.onClose,
  });

  @override
  Widget build(BuildContext context) {
    Color tierColor;
    switch (currentTier) {
      case ConnectionTier.directLan:
        tierColor = DesktopTheme.success;
        break;
      case ConnectionTier.directRemote:
        tierColor = DesktopTheme.accent;
        break;
      case ConnectionTier.meshOverlay:
        tierColor = DesktopTheme.accentPurple;
        break;
      case ConnectionTier.blindRelay:
        tierColor = DesktopTheme.warning;
        break;
    }

    return Container(
      height: 38,
      color: DesktopTheme.surface,
      padding: const EdgeInsets.symmetric(horizontal: 12),
      child: Row(
        children: [
          Expanded(
            child: Row(
              children: [
                const Icon(Icons.hub, color: DesktopTheme.accent, size: 18),
                const SizedBox(width: 8),
                const Flexible(
                  child: Text(
                    'Universal Media Hub',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      color: DesktopTheme.textPrimary,
                      fontSize: 13,
                      fontWeight: FontWeight.bold,
                      letterSpacing: 0.3,
                    ),
                  ),
                ),
                const SizedBox(width: 10),
                Container(
                  padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
                  decoration: BoxDecoration(
                    color: tierColor.withAlpha(30),
                    borderRadius: BorderRadius.circular(4),
                    border: Border.all(color: tierColor.withAlpha(100), width: 0.8),
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Container(
                        width: 6,
                        height: 6,
                        decoration: BoxDecoration(color: tierColor, shape: BoxShape.circle),
                      ),
                      const SizedBox(width: 6),
                      Text(
                        currentTier.label,
                        style: TextStyle(color: tierColor, fontSize: 10, fontWeight: FontWeight.bold),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(width: 8),
          // Window Control Buttons
          _WindowButton(
            icon: Icons.minimize,
            onPressed: onMinimize ?? () {},
            tooltip: 'Minimize',
          ),
          _WindowButton(
            icon: Icons.crop_square,
            onPressed: onMaximize ?? () {},
            tooltip: 'Maximize',
          ),
          _WindowButton(
            icon: Icons.close,
            isClose: true,
            onPressed: onClose ?? () {},
            tooltip: 'Close',
          ),
        ],
      ),
    );
  }
}

class _WindowButton extends StatelessWidget {
  final IconData icon;
  final VoidCallback onPressed;
  final String tooltip;
  final bool isClose;

  const _WindowButton({
    required this.icon,
    required this.onPressed,
    required this.tooltip,
    this.isClose = false,
  });

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: tooltip,
      child: InkWell(
        onTap: onPressed,
        hoverColor: isClose ? DesktopTheme.danger.withAlpha(200) : DesktopTheme.surfaceLight,
        child: SizedBox(
          width: 40,
          height: 38,
          child: Icon(
            icon,
            size: 15,
            color: DesktopTheme.textSecondary,
          ),
        ),
      ),
    );
  }
}
