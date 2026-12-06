import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../screens/desktop_media_view.dart';
import '../screens/desktop_files_view.dart';
import '../screens/desktop_storage_view.dart';
import '../screens/desktop_hub_view.dart';
import '../screens/desktop_settings_view.dart';
import 'custom_titlebar.dart';
import 'desktop_sidebar.dart';

class DesktopShell extends ConsumerStatefulWidget {
  const DesktopShell({super.key});

  @override
  ConsumerState<DesktopShell> createState() => _DesktopShellState();
}

class _DesktopShellState extends ConsumerState<DesktopShell> {
  int _selectedIndex = 0;
  bool _isSidebarExpanded = true;

  List<Widget> get _views => [
        const DesktopMediaView(),
        const DesktopFilesView(),
        const DesktopStorageView(),
        DesktopHubView(
          onNavigate: (idx) => setState(() => _selectedIndex = idx),
        ),
        const DesktopSettingsView(),
      ];

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      ref.read(authNotifierProvider.notifier).initialize();
      ref.read(mediaNotifierProvider.notifier).loadAll();
      ref.read(storageNotifierProvider.notifier).loadRoots();
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Column(
        children: [
          // Frameless Custom Titlebar
          CustomTitlebar(
            currentTier: ConnectionTier.directLan,
            onMinimize: () {},
            onMaximize: () {},
            onClose: () {},
          ),
          // Main Body
          Expanded(
            child: Row(
              children: [
                DesktopSidebar(
                  selectedIndex: _selectedIndex,
                  onDestinationSelected: (index) {
                    setState(() {
                      _selectedIndex = index;
                    });
                  },
                  isExpanded: _isSidebarExpanded,
                  onToggleExpand: () {
                    setState(() {
                      _isSidebarExpanded = !_isSidebarExpanded;
                    });
                  },
                ),
                const VerticalDivider(width: 1, thickness: 1, color: Color(0xFF1F2937)),
                Expanded(
                  child: IndexedStack(
                    index: _selectedIndex,
                    children: _views,
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
