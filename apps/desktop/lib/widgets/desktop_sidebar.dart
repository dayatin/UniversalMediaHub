import 'package:flutter/material.dart';
import 'package:client_core/client_core.dart';
import '../theme/desktop_theme.dart';

class DesktopSidebar extends StatelessWidget {
  final int selectedIndex;
  final ValueChanged<int> onDestinationSelected;
  final bool isExpanded;
  final VoidCallback onToggleExpand;

  const DesktopSidebar({
    super.key,
    required this.selectedIndex,
    required this.onDestinationSelected,
    required this.isExpanded,
    required this.onToggleExpand,
  });

  @override
  Widget build(BuildContext context) {
    return AnimatedContainer(
      duration: UmhResponsive.animationDuration(context, const Duration(milliseconds: 200)),
      width: isExpanded ? 220 : 64,
      color: DesktopTheme.surface,
      child: Column(
        children: [
          const SizedBox(height: 12),
          _SidebarItem(
            icon: Icons.movie_outlined,
            selectedIcon: Icons.movie_rounded,
            label: 'Media Library',
            isSelected: selectedIndex == 0,
            isExpanded: isExpanded,
            onTap: () => onDestinationSelected(0),
          ),
          _SidebarItem(
            icon: Icons.folder_shared_outlined,
            selectedIcon: Icons.folder_shared_rounded,
            label: 'Remote Files',
            isSelected: selectedIndex == 1,
            isExpanded: isExpanded,
            onTap: () => onDestinationSelected(1),
          ),
          _SidebarItem(
            icon: Icons.storage_outlined,
            selectedIcon: Icons.storage_rounded,
            label: 'Storage Studio',
            isSelected: selectedIndex == 2,
            isExpanded: isExpanded,
            onTap: () => onDestinationSelected(2),
          ),
          _SidebarItem(
            icon: Icons.hub_outlined,
            selectedIcon: Icons.hub_rounded,
            label: 'Diagnostics',
            isSelected: selectedIndex == 3,
            isExpanded: isExpanded,
            onTap: () => onDestinationSelected(3),
          ),
          _SidebarItem(
            icon: Icons.settings_outlined,
            selectedIcon: Icons.settings_rounded,
            label: 'Settings',
            isSelected: selectedIndex == 4,
            isExpanded: isExpanded,
            onTap: () => onDestinationSelected(4),
          ),
          const Spacer(),
          const Divider(height: 1, color: DesktopTheme.surfaceLight),
          IconButton(
            icon: Icon(
              isExpanded ? Icons.chevron_left : Icons.chevron_right,
              color: DesktopTheme.textSecondary,
              size: 20,
            ),
            onPressed: onToggleExpand,
            tooltip: isExpanded ? 'Collapse Sidebar' : 'Expand Sidebar',
          ),
          const SizedBox(height: 8),
        ],
      ),
    );
  }
}

class _SidebarItem extends StatelessWidget {
  final IconData icon;
  final IconData selectedIcon;
  final String label;
  final bool isSelected;
  final bool isExpanded;
  final VoidCallback onTap;

  const _SidebarItem({
    required this.icon,
    required this.selectedIcon,
    required this.label,
    required this.isSelected,
    required this.isExpanded,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    return Semantics(
      button: true,
      selected: isSelected,
      label: label,
      child: Container(
        margin: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
        decoration: BoxDecoration(
          color: isSelected ? DesktopTheme.surfaceLight : Colors.transparent,
          borderRadius: BorderRadius.circular(8),
          border: isSelected
              ? Border.all(color: DesktopTheme.accent.withAlpha(80), width: 1)
              : null,
        ),
        child: Material(
          color: Colors.transparent,
          child: InkWell(
            onTap: onTap,
            focusColor: DesktopTheme.accent.withAlpha(45),
            borderRadius: BorderRadius.circular(8),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
              child: Row(
                children: [
                  Icon(
                    isSelected ? selectedIcon : icon,
                    color: isSelected ? DesktopTheme.accent : DesktopTheme.textSecondary,
                    size: 20,
                  ),
                  if (isExpanded) ...[
                    const SizedBox(width: 12),
                    Expanded(
                      child: Text(
                        label,
                        style: TextStyle(
                          color: isSelected ? DesktopTheme.textPrimary : DesktopTheme.textSecondary,
                          fontWeight: isSelected ? FontWeight.bold : FontWeight.w500,
                          fontSize: 13,
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
