import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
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
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.digit1, control: true): () =>
            setState(() => _selectedIndex = 0),
        const SingleActivator(LogicalKeyboardKey.digit2, control: true): () =>
            setState(() => _selectedIndex = 1),
        const SingleActivator(LogicalKeyboardKey.digit3, control: true): () =>
            setState(() => _selectedIndex = 2),
        const SingleActivator(LogicalKeyboardKey.digit4, control: true): () =>
            setState(() => _selectedIndex = 3),
        const SingleActivator(LogicalKeyboardKey.digit5, control: true): () =>
            setState(() => _selectedIndex = 4),
      },
      child: FocusTraversalGroup(
        policy: ReadingOrderTraversalPolicy(),
        child: Focus(
          autofocus: true,
          child: LayoutBuilder(
          builder: (context, constraints) {
            final tier = UmhResponsive.tierForWidth(constraints.maxWidth);
            final isCompact = tier == UmhLayoutTier.compact;
            final effectiveExpanded =
                tier == UmhLayoutTier.medium ? false : _isSidebarExpanded;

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
                    child: isCompact
                        ? IndexedStack(
                            index: _selectedIndex,
                            children: _views,
                          )
                        : Row(
                            children: [
                              DesktopSidebar(
                                selectedIndex: _selectedIndex,
                                onDestinationSelected: (index) {
                                  setState(() {
                                    _selectedIndex = index;
                                  });
                                },
                                isExpanded: effectiveExpanded,
                                onToggleExpand: () {
                                  setState(() {
                                    _isSidebarExpanded = !_isSidebarExpanded;
                                  });
                                },
                              ),
                              const VerticalDivider(
                                  width: 1, thickness: 1, color: Color(0xFF1F2937)),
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
              bottomNavigationBar: isCompact
                  ? NavigationBar(
                      selectedIndex: _selectedIndex,
                      onDestinationSelected: (index) =>
                          setState(() => _selectedIndex = index),
                      destinations: const [
                        NavigationDestination(
                          icon: Icon(Icons.movie_outlined),
                          selectedIcon: Icon(Icons.movie),
                          label: 'Media',
                        ),
                        NavigationDestination(
                          icon: Icon(Icons.folder_shared_outlined),
                          selectedIcon: Icon(Icons.folder_shared),
                          label: 'Files',
                        ),
                        NavigationDestination(
                          icon: Icon(Icons.storage_outlined),
                          selectedIcon: Icon(Icons.storage),
                          label: 'Storage',
                        ),
                        NavigationDestination(
                          icon: Icon(Icons.hub_outlined),
                          selectedIcon: Icon(Icons.hub),
                          label: 'Hub',
                        ),
                        NavigationDestination(
                          icon: Icon(Icons.settings_outlined),
                          selectedIcon: Icon(Icons.settings),
                          label: 'Settings',
                        ),
                      ],
                    )
                  : null,
            );
          },
        ),
        ),
      ),
    );
  }
}
