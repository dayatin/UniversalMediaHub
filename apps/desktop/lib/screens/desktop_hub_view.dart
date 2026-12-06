import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/desktop_theme.dart';

class DesktopHubView extends ConsumerWidget {
  final ValueChanged<int>? onNavigate;

  const DesktopHubView({super.key, this.onNavigate});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final authState = ref.watch(authNotifierProvider);
    final storageState = ref.watch(storageNotifierProvider);
    final mediaState = ref.watch(mediaNotifierProvider);

    return Scaffold(
      backgroundColor: DesktopTheme.background,
      body: ListView(
        padding: const EdgeInsets.all(24),
        children: [
          const Text(
            'Platform, Architecture & Quick Hub',
            style: TextStyle(fontSize: 22, fontWeight: FontWeight.bold),
          ),
          const SizedBox(height: 6),
          const Text(
            'One-click navigation across UMH capabilities, client platforms, remote access methods, and backend crates.',
            style: TextStyle(fontSize: 13, color: DesktopTheme.textSecondary),
          ),
          const SizedBox(height: 20),

          // Live Summary Cards (adaptive Row on wide windows, stacked vertically when docked narrow)
          LayoutBuilder(
            builder: (context, constraints) {
              final cards = [
                _MetricCard(
                  title: 'Indexed Titles',
                  value: '${mediaState.movies.length} Movies • ${mediaState.series.length} Series',
                  icon: Icons.movie_filter,
                  accent: DesktopTheme.accent,
                  onTap: () => onNavigate?.call(0),
                ),
                _MetricCard(
                  title: 'Enrolled Volumes',
                  value: '${storageState.roots.length} Root(s)',
                  icon: Icons.dns,
                  accent: DesktopTheme.success,
                  onTap: () => onNavigate?.call(2),
                ),
                _MetricCard(
                  title: 'Session Identity',
                  value: authState.account?.username ?? 'Guest',
                  icon: Icons.verified_user,
                  accent: DesktopTheme.accentPurple,
                  onTap: () => onNavigate?.call(4),
                ),
              ];

              if (constraints.maxWidth < 700) {
                return Column(
                  children: [
                    cards[0],
                    const SizedBox(height: 12),
                    cards[1],
                    const SizedBox(height: 12),
                    cards[2],
                  ],
                );
              }

              return Row(
                children: [
                  Expanded(child: cards[0]),
                  const SizedBox(width: 12),
                  Expanded(child: cards[1]),
                  const SizedBox(width: 12),
                  Expanded(child: cards[2]),
                ],
              );
            },
          ),
          const SizedBox(height: 24),

          // Quick Navigation Shortcuts
          const Text(
            'Quick Workspace Navigation',
            style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold),
          ),
          const SizedBox(height: 12),
          Wrap(
            spacing: 12,
            runSpacing: 12,
            children: [
              _ActionChipCard(
                label: 'Streaming & Catalog',
                subtitle: 'Open media spotlight & playback',
                icon: Icons.play_circle_outline,
                onTap: () => onNavigate?.call(0),
              ),
              _ActionChipCard(
                label: 'Virtual File Browser',
                subtitle: 'Browse folders, upload & download',
                icon: Icons.folder_open,
                onTap: () => onNavigate?.call(1),
              ),
              _ActionChipCard(
                label: 'Volumes & Onboarding',
                subtitle: 'Inspect disks, USB & NAS mounts',
                icon: Icons.storage,
                onTap: () => onNavigate?.call(2),
              ),
              _ActionChipCard(
                label: 'Network & Preferences',
                subtitle: 'Probe LAN / VPN / Relay tiers',
                icon: Icons.tune,
                onTap: () => onNavigate?.call(4),
              ),
            ],
          ),
          const SizedBox(height: 24),

          // Architecture & Platforms Overview
          Card(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: const [
                  Text(
                    'Universal Media Hub Architecture',
                    style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold),
                  ),
                  SizedBox(height: 12),
                  _ArchRow(
                    layer: 'Client Suite',
                    detail: 'Web SPA (SvelteKit) • Desktop (libmpv) • Mobile (Media3/AVPlayer) • Android TV (D-pad)',
                  ),
                  _ArchRow(
                    layer: 'Networking & Remote',
                    detail: 'Direct LAN (0.0.0.0:8080) • Tailscale/WireGuard • Caddy/Nginx/Traefik HTTPS • Blind Relay (9090/9091)',
                  ),
                  _ArchRow(
                    layer: 'Core Rust Host',
                    detail: 'umh-api (Axum) • umh-storage (VFS/SQLite WAL) • umh-media • umh-streaming (HLS/DirectPlay)',
                  ),
                  _ArchRow(
                    layer: 'Security & Extensions',
                    detail: 'umh-identity (Argon2id) • umh-crypto (Ed25519/BLAKE3) • umh-plugins (Wasmtime) • umh-ai • umh-federation',
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _MetricCard extends StatelessWidget {
  final String title;
  final String value;
  final IconData icon;
  final Color accent;
  final VoidCallback onTap;

  const _MetricCard({
    required this.title,
    required this.value,
    required this.icon,
    required this.accent,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    return Card(
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(10),
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Row(
            children: [
              Icon(icon, color: accent, size: 28),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(title, style: const TextStyle(fontSize: 12, color: DesktopTheme.textSecondary)),
                    const SizedBox(height: 4),
                    Text(value, style: const TextStyle(fontSize: 14, fontWeight: FontWeight.bold)),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _ActionChipCard extends StatelessWidget {
  final String label;
  final String subtitle;
  final IconData icon;
  final VoidCallback onTap;

  const _ActionChipCard({
    required this.label,
    required this.subtitle,
    required this.icon,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      width: 240,
      child: Card(
        child: InkWell(
          onTap: onTap,
          borderRadius: BorderRadius.circular(10),
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Icon(icon, color: DesktopTheme.accent, size: 22),
                const SizedBox(height: 8),
                Text(label, style: const TextStyle(fontSize: 14, fontWeight: FontWeight.bold)),
                const SizedBox(height: 4),
                Text(subtitle, style: const TextStyle(fontSize: 11, color: DesktopTheme.textSecondary)),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _ArchRow extends StatelessWidget {
  final String layer;
  final String detail;

  const _ArchRow({required this.layer, required this.detail});

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 6),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox(
            width: 170,
            child: Text(
              layer,
              style: const TextStyle(fontWeight: FontWeight.bold, fontSize: 13, color: DesktopTheme.accent),
            ),
          ),
          Expanded(
            child: Text(
              detail,
              style: const TextStyle(fontSize: 12, color: DesktopTheme.textSecondary),
            ),
          ),
        ],
      ),
    );
  }
}
