import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../screens/media_screen.dart';
import '../screens/files_screen.dart';
import '../screens/storage_screen.dart';
import '../screens/profile_screen.dart';
import '../theme/app_theme.dart';

class MobileShell extends ConsumerStatefulWidget {
  const MobileShell({super.key});

  @override
  ConsumerState<MobileShell> createState() => _MobileShellState();
}

class _MobileShellState extends ConsumerState<MobileShell> {
  int _currentIndex = 0;

  final List<Widget> _screens = const [
    MediaScreen(),
    FilesScreen(),
    StorageScreen(),
    ProfileScreen(),
  ];

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _initializeClient();
    });
  }

  Future<void> _initializeClient() async {
    await ref.read(serverConnectionProvider.notifier).initialize();
    if (!mounted) return;
    ref.read(authNotifierProvider.notifier).initialize();
    ref.read(mediaNotifierProvider.notifier).loadAll();
    ref.read(storageNotifierProvider.notifier).loadRoots();
    ref.read(offlineModeProvider.notifier).initialize();
  }

  Widget _buildQuickConnectBar(BuildContext context) {
    final authState = ref.watch(authNotifierProvider);
    final connState = ref.watch(serverConnectionProvider);
    if (authState.isAuthenticated) {
      return const SizedBox.shrink();
    }
    return Material(
      color: AppTheme.surface,
      child: InkWell(
        onTap: () => showServerConnectDialog(context, accentColor: AppTheme.accent),
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
          decoration: const BoxDecoration(
            border: Border(bottom: BorderSide(color: AppTheme.surfaceLight)),
          ),
          child: Row(
            children: [
              const Icon(Icons.dns_outlined, size: 16, color: AppTheme.accent),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  'Hub: ${connState.displayHost} • Tap to set domain & sign in',
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(fontSize: 12, color: AppTheme.textSecondary),
                ),
              ),
              const Text(
                'Connect',
                style: TextStyle(
                  fontSize: 12,
                  fontWeight: FontWeight.bold,
                  color: AppTheme.accent,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return FocusTraversalGroup(
      policy: ReadingOrderTraversalPolicy(),
      child: LayoutBuilder(
        builder: (context, constraints) {
          final tier = UmhResponsive.tierForWidth(constraints.maxWidth);
          final isTabletOrWide = tier != UmhLayoutTier.compact;
          final isExtended =
              tier == UmhLayoutTier.expanded || tier == UmhLayoutTier.wide;

          if (isTabletOrWide) {
            return Scaffold(
              body: SafeArea(
                child: Row(
                  children: [
                    NavigationRail(
                      extended: isExtended,
                      backgroundColor: AppTheme.surface,
                      selectedIndex: _currentIndex,
                      onDestinationSelected: (index) {
                        setState(() {
                          _currentIndex = index;
                        });
                      },
                      selectedIconTheme: const IconThemeData(color: AppTheme.accent),
                      unselectedIconTheme: const IconThemeData(color: AppTheme.textSecondary),
                      selectedLabelTextStyle: const TextStyle(
                        color: AppTheme.accent,
                        fontWeight: FontWeight.bold,
                      ),
                      unselectedLabelTextStyle: const TextStyle(color: AppTheme.textSecondary),
                      labelType: isExtended
                          ? NavigationRailLabelType.none
                          : NavigationRailLabelType.all,
                      destinations: const [
                        NavigationRailDestination(
                          icon: Icon(Icons.movie_outlined),
                          selectedIcon: Icon(Icons.movie),
                          label: Text('Media'),
                        ),
                        NavigationRailDestination(
                          icon: Icon(Icons.folder_outlined),
                          selectedIcon: Icon(Icons.folder),
                          label: Text('Files'),
                        ),
                        NavigationRailDestination(
                          icon: Icon(Icons.storage_outlined),
                          selectedIcon: Icon(Icons.storage),
                          label: Text('Storage'),
                        ),
                        NavigationRailDestination(
                          icon: Icon(Icons.person_outline),
                          selectedIcon: Icon(Icons.person),
                          label: Text('Profile'),
                        ),
                      ],
                    ),
                    const VerticalDivider(thickness: 1, width: 1, color: AppTheme.surfaceLight),
                    Expanded(
                      child: Column(
                        children: [
                          OfflineStatusBanner(
                            accentColor: AppTheme.accent,
                            onOpenDownloads: () => setState(() => _currentIndex = 3),
                          ),
                          _buildQuickConnectBar(context),
                          Expanded(
                            child: IndexedStack(
                              index: _currentIndex,
                              children: _screens,
                            ),
                          ),
                          const UmhAudioMiniPlayerBar(
                            accentColor: AppTheme.accent,
                            backgroundColor: AppTheme.surface,
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            );
          }

          return Scaffold(
            body: Column(
              children: [
                OfflineStatusBanner(
                  accentColor: AppTheme.accent,
                  onOpenDownloads: () => setState(() => _currentIndex = 3),
                ),
                _buildQuickConnectBar(context),
                Expanded(
                  child: IndexedStack(
                    index: _currentIndex,
                    children: _screens,
                  ),
                ),
                const UmhAudioMiniPlayerBar(
                  accentColor: AppTheme.accent,
                  backgroundColor: AppTheme.surface,
                ),
              ],
            ),
            bottomNavigationBar: NavigationBar(
              selectedIndex: _currentIndex,
              onDestinationSelected: (index) {
                setState(() {
                  _currentIndex = index;
                });
              },
              destinations: const [
                NavigationDestination(
                  icon: Icon(Icons.movie_outlined),
                  selectedIcon: Icon(Icons.movie_rounded),
                  label: 'Media',
                ),
                NavigationDestination(
                  icon: Icon(Icons.folder_outlined),
                  selectedIcon: Icon(Icons.folder_rounded),
                  label: 'Files',
                ),
                NavigationDestination(
                  icon: Icon(Icons.storage_outlined),
                  selectedIcon: Icon(Icons.storage_rounded),
                  label: 'Storage',
                ),
                NavigationDestination(
                  icon: Icon(Icons.person_outline),
                  selectedIcon: Icon(Icons.person_rounded),
                  label: 'Profile',
                ),
              ],
            ),
        );
        },
      ),
    );
  }
}
