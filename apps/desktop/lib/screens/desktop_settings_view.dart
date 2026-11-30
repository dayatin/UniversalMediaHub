import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/desktop_theme.dart';

class DesktopSettingsView extends ConsumerStatefulWidget {
  const DesktopSettingsView({super.key});

  @override
  ConsumerState<DesktopSettingsView> createState() => _DesktopSettingsViewState();
}

class _DesktopSettingsViewState extends ConsumerState<DesktopSettingsView> {
  final TextEditingController _urlController = TextEditingController(text: 'http://127.0.0.1:8080');
  List<ConnectionCandidate> _probedCandidates = [];
  bool _isProbing = false;

  @override
  void dispose() {
    _urlController.dispose();
    super.dispose();
  }

  Future<void> _runHappyEyeballsProbe() async {
    setState(() {
      _isProbing = true;
    });

    final prober = HappyEyeballsProber();
    final candidates = [
      ConnectionCandidate(
        tier: ConnectionTier.directLan,
        uri: Uri.parse(_urlController.text),
      ),
      ConnectionCandidate(
        tier: ConnectionTier.directRemote,
        uri: Uri.parse('http://remote.example.com:8080'),
      ),
      ConnectionCandidate(
        tier: ConnectionTier.meshOverlay,
        uri: Uri.parse('http://100.64.0.1:8080'),
      ),
      ConnectionCandidate(
        tier: ConnectionTier.blindRelay,
        uri: Uri.parse('https://relay.example.com'),
      ),
    ];

    final results = <ConnectionCandidate>[];
    for (final c in candidates) {
      final res = await prober.probeCandidate(c);
      results.add(res);
    }

    setState(() {
      _probedCandidates = results;
      _isProbing = false;
    });
  }

  @override
  Widget build(BuildContext context) {
    final authState = ref.watch(authNotifierProvider);

    return Scaffold(
      backgroundColor: DesktopTheme.background,
      body: ListView(
        padding: const EdgeInsets.all(24),
        children: [
          const Text(
            'Settings & Network Diagnostics',
            style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold),
          ),
          const SizedBox(height: 20),

          // Server Endpoint Card
          Card(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Text(
                    'Server Endpoint & Prober',
                    style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold),
                  ),
                  const SizedBox(height: 12),
                  Row(
                    children: [
                      Expanded(
                        child: TextField(
                          controller: _urlController,
                          style: const TextStyle(fontSize: 13, fontFamily: 'monospace'),
                          decoration: InputDecoration(
                            labelText: 'Hub Server URL',
                            filled: true,
                            fillColor: DesktopTheme.surfaceLight,
                            border: OutlineInputBorder(borderRadius: BorderRadius.circular(6)),
                          ),
                        ),
                      ),
                      const SizedBox(width: 12),
                      ElevatedButton.icon(
                        onPressed: _isProbing ? null : _runHappyEyeballsProbe,
                        style: ElevatedButton.styleFrom(
                          backgroundColor: DesktopTheme.accent,
                          foregroundColor: Colors.black,
                          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 16),
                        ),
                        icon: _isProbing
                            ? const SizedBox(
                                width: 16,
                                height: 16,
                                child: CircularProgressIndicator(strokeWidth: 2),
                              )
                            : const Icon(Icons.speed, size: 18),
                        label: const Text('Probe Tiers'),
                      ),
                    ],
                  ),

                  // Probed results
                  if (_probedCandidates.isNotEmpty) ...[
                    const SizedBox(height: 16),
                    const Text('Probe Results (4-Tier Happy Eyeballs):',
                        style: TextStyle(fontWeight: FontWeight.bold, fontSize: 13)),
                    const SizedBox(height: 8),
                    ..._probedCandidates.map((c) {
                      return Padding(
                        padding: const EdgeInsets.symmetric(vertical: 4),
                        child: Row(
                          children: [
                            Icon(
                              c.isReachable ? Icons.check_circle : Icons.cancel,
                              color: c.isReachable ? DesktopTheme.success : DesktopTheme.danger,
                              size: 16,
                            ),
                            const SizedBox(width: 8),
                            Text('${c.tier.label}: ',
                                style: const TextStyle(fontWeight: FontWeight.bold, fontSize: 12)),
                            Text(c.uri.toString(),
                                style: const TextStyle(fontFamily: 'monospace', fontSize: 11)),
                            const Spacer(),
                            Text(
                              c.isReachable ? '${c.latencyMs}ms' : 'Unreachable',
                              style: TextStyle(
                                fontSize: 11,
                                color: c.isReachable
                                    ? DesktopTheme.textSecondary
                                    : DesktopTheme.danger,
                              ),
                            ),
                          ],
                        ),
                      );
                    }),
                  ],
                ],
              ),
            ),
          ),
          const SizedBox(height: 20),

          // User Profile Card
          Card(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Text('Active Account & Profiles',
                      style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold)),
                  const SizedBox(height: 12),
                  ListTile(
                    contentPadding: EdgeInsets.zero,
                    leading: CircleAvatar(
                      backgroundColor: DesktopTheme.accent.withAlpha(40),
                      child: const Icon(Icons.person, color: DesktopTheme.accent),
                    ),
                    title: Text(authState.account?.username ?? 'Not Signed In',
                        style: const TextStyle(fontWeight: FontWeight.bold)),
                    subtitle: Text('Role: ${authState.account?.role.toJson() ?? 'None'}'),
                    trailing: OutlinedButton(
                      onPressed: () => ref.read(authNotifierProvider.notifier).logout(),
                      style: OutlinedButton.styleFrom(foregroundColor: DesktopTheme.danger),
                      child: const Text('Log Out'),
                    ),
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 20),

          // Keyboard Shortcuts Reference
          Card(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Text('Desktop Keyboard Shortcuts',
                      style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold)),
                  const SizedBox(height: 12),
                  const _ShortcutRow(keyLabel: 'Space', description: 'Play / Pause video playback'),
                  const _ShortcutRow(keyLabel: 'Left / Right', description: 'Seek backward / forward 10s'),
                  const _ShortcutRow(keyLabel: 'Up / Down', description: 'Adjust volume +/- 5%'),
                  const _ShortcutRow(keyLabel: 'F11', description: 'Toggle fullscreen window mode'),
                  const _ShortcutRow(keyLabel: 'Ctrl + F', description: 'Focus media search bar'),
                  const _ShortcutRow(keyLabel: 'Esc', description: 'Close modal or exit fullscreen'),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _ShortcutRow extends StatelessWidget {
  final String keyLabel;
  final String description;

  const _ShortcutRow({required this.keyLabel, required this.description});

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Row(
        children: [
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
            decoration: BoxDecoration(
              color: DesktopTheme.surfaceLight,
              borderRadius: BorderRadius.circular(4),
              border: Border.all(color: DesktopTheme.textMuted.withAlpha(60)),
            ),
            child: Text(
              keyLabel,
              style: const TextStyle(
                fontFamily: 'monospace',
                fontSize: 11,
                fontWeight: FontWeight.bold,
                color: DesktopTheme.accent,
              ),
            ),
          ),
          const SizedBox(width: 16),
          Text(description, style: const TextStyle(fontSize: 13, color: DesktopTheme.textSecondary)),
        ],
      ),
    );
  }
}
