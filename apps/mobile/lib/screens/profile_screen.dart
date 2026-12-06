import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/app_theme.dart';

class ProfileScreen extends ConsumerWidget {
  const ProfileScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final authState = ref.watch(authNotifierProvider);

    return Scaffold(
      appBar: AppBar(
        title: const Text('Account & Profiles'),
      ),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          // Account Summary Card
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16.0),
              child: Row(
                children: [
                  CircleAvatar(
                    radius: 28,
                    backgroundColor: AppTheme.accent.withAlpha(40),
                    child: const Icon(Icons.person, color: AppTheme.accent, size: 32),
                  ),
                  const SizedBox(width: 16),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          authState.account?.username ?? 'Guest User',
                          style: const TextStyle(
                            fontSize: 18,
                            fontWeight: FontWeight.bold,
                            color: AppTheme.textPrimary,
                          ),
                        ),
                        const SizedBox(height: 4),
                        Container(
                          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
                          decoration: BoxDecoration(
                            color: AppTheme.surfaceLight,
                            borderRadius: BorderRadius.circular(4),
                          ),
                          child: Text(
                            authState.account?.role.toJson() ?? 'Standard',
                            style: const TextStyle(
                              color: AppTheme.accent,
                              fontSize: 11,
                              fontWeight: FontWeight.bold,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 24),

          // Profiles Section
          const Text(
            'Profiles',
            style: TextStyle(
              fontSize: 16,
              fontWeight: FontWeight.bold,
              color: AppTheme.textPrimary,
            ),
          ),
          const SizedBox(height: 12),

          if (authState.account?.profiles.isEmpty ?? true)
            const Text('No profiles available', style: TextStyle(color: AppTheme.textMuted))
          else
            ...authState.account!.profiles.map((profile) {
              final isActive = authState.activeProfile?.id == profile.id;
              return Card(
                margin: const EdgeInsets.only(bottom: 8),
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(10),
                  side: BorderSide(
                    color: isActive ? AppTheme.accent : AppTheme.surfaceLight,
                    width: isActive ? 1.5 : 1,
                  ),
                ),
                child: ListTile(
                  leading: CircleAvatar(
                    radius: 18,
                    backgroundColor: isActive ? AppTheme.accent : AppTheme.surfaceLight,
                    child: Text(
                      profile.name.substring(0, 1).toUpperCase(),
                      style: TextStyle(
                        color: isActive ? Colors.black : AppTheme.textPrimary,
                        fontWeight: FontWeight.bold,
                      ),
                    ),
                  ),
                  title: Text(
                    profile.name,
                    style: const TextStyle(
                      fontWeight: FontWeight.w600,
                      color: AppTheme.textPrimary,
                    ),
                  ),
                  subtitle: Text(
                    profile.isKids ? 'Kids Profile (Max Rating: ${profile.maxAgeRating})' : 'Standard Profile',
                    style: const TextStyle(color: AppTheme.textMuted, fontSize: 12),
                  ),
                  trailing: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      if (profile.hasPin)
                        const Icon(Icons.lock, size: 16, color: AppTheme.accentPurple),
                      const SizedBox(width: 8),
                      if (isActive)
                        const Icon(Icons.check_circle, color: AppTheme.accent, size: 20)
                      else
                        OutlinedButton(
                          onPressed: () {
                            ref
                                .read(authNotifierProvider.notifier)
                                .switchProfile(profile.id);
                          },
                          style: OutlinedButton.styleFrom(
                            visualDensity: VisualDensity.compact,
                            foregroundColor: AppTheme.textPrimary,
                            side: const BorderSide(color: AppTheme.surfaceLight),
                          ),
                          child: const Text('Switch', style: TextStyle(fontSize: 12)),
                        ),
                    ],
                  ),
                ),
              );
            }),

          const SizedBox(height: 24),

          // Hub Connection & Platform Shortcuts
          const Text(
            'Hub Access & Quick Actions',
            style: TextStyle(
              fontSize: 16,
              fontWeight: FontWeight.bold,
              color: AppTheme.textPrimary,
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: Column(
              children: [
                ListTile(
                  leading: const Icon(Icons.sync, color: AppTheme.accent),
                  title: const Text('Sync Library & Roots', style: TextStyle(fontSize: 14, fontWeight: FontWeight.w600)),
                  subtitle: const Text('Refresh media catalog and enrolled storage', style: TextStyle(fontSize: 12, color: AppTheme.textMuted)),
                  onTap: () {
                    ref.read(mediaNotifierProvider.notifier).loadAll();
                    ref.read(storageNotifierProvider.notifier).loadRoots();
                  },
                ),
                const Divider(height: 1, color: AppTheme.surfaceLight),
                const ListTile(
                  leading: Icon(Icons.public, color: AppTheme.accentPurple),
                  title: Text('Remote Access Modes', style: TextStyle(fontSize: 14, fontWeight: FontWeight.w600)),
                  subtitle: Text('LAN (0.0.0.0:8080) • Tailscale VPN • Reverse Proxy • Relay', style: TextStyle(fontSize: 12, color: AppTheme.textMuted)),
                ),
              ],
            ),
          ),

          const SizedBox(height: 24),

          // Logout Button
          ElevatedButton.icon(
            onPressed: () => ref.read(authNotifierProvider.notifier).logout(),
            style: ElevatedButton.styleFrom(
              backgroundColor: AppTheme.surfaceLight,
              foregroundColor: AppTheme.danger,
              padding: const EdgeInsets.symmetric(vertical: 14),
              shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
            ),
            icon: const Icon(Icons.logout, size: 18),
            label: const Text('Log Out', style: TextStyle(fontWeight: FontWeight.bold)),
          ),
        ],
      ),
    );
  }
}
