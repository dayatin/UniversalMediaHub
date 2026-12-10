import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../providers/providers.dart';

/// Opens a shared, keyboard/D-pad-friendly dialog to configure one persistent
/// Hub domain URL (so IPs/ports never need updating across Wi-Fi/mobile networks)
/// and sign into the UMH server.
Future<bool?> showServerConnectDialog(
  BuildContext context, {
  Color accentColor = const Color(0xFF00E5FF),
}) {
  return showDialog<bool>(
    context: context,
    builder: (dialogContext) => _ServerConnectDialog(accentColor: accentColor),
  );
}

class _ServerConnectDialog extends ConsumerStatefulWidget {
  final Color accentColor;

  const _ServerConnectDialog({required this.accentColor});

  @override
  ConsumerState<_ServerConnectDialog> createState() => _ServerConnectDialogState();
}

class _ServerConnectDialogState extends ConsumerState<_ServerConnectDialog> {
  late final TextEditingController _urlController;
  final TextEditingController _usernameController = TextEditingController(text: 'admin');
  final TextEditingController _passwordController = TextEditingController();
  bool _obscurePassword = true;
  bool _isSubmitting = false;
  String? _localMessage;
  bool _localSuccess = false;

  @override
  void initState() {
    super.initState();
    final currentUrl = ref.read(serverConnectionProvider).serverUrl;
    _urlController = TextEditingController(text: currentUrl);
    final currentUser = ref.read(authNotifierProvider).account?.username;
    if (currentUser != null && currentUser.isNotEmpty) {
      _usernameController.text = currentUser;
    }
  }

  @override
  void dispose() {
    _urlController.dispose();
    _usernameController.dispose();
    _passwordController.dispose();
    super.dispose();
  }

  Future<void> _saveAndTestOnly() async {
    setState(() {
      _isSubmitting = true;
      _localMessage = null;
    });
    final ok = await ref
        .read(serverConnectionProvider.notifier)
        .saveServerUrl(_urlController.text);
    final conn = ref.read(serverConnectionProvider);
    if (!mounted) return;
    setState(() {
      _isSubmitting = false;
      _urlController.text = conn.serverUrl;
      _localSuccess = ok;
      _localMessage = conn.errorMessage ?? conn.statusMessage;
    });
    if (ok) {
      await ref.read(offlineModeProvider.notifier).setOfflineMode(false);
    }
  }

  Future<void> _saveDomainAndSignIn() async {
    setState(() {
      _isSubmitting = true;
      _localMessage = null;
    });

    final serverNotifier = ref.read(serverConnectionProvider.notifier);
    await serverNotifier.saveServerUrl(_urlController.text, testReachability: false);
    final conn = ref.read(serverConnectionProvider);
    if (conn.errorMessage != null) {
      if (!mounted) return;
      setState(() {
        _isSubmitting = false;
        _localSuccess = false;
        _localMessage = conn.errorMessage;
      });
      return;
    }

    final ok = await ref.read(authNotifierProvider.notifier).login(
          _usernameController.text.trim(),
          _passwordController.text,
        );

    if (!mounted) return;
    if (ok) {
      // Refresh library, storage, and connectivity against the newly configured domain.
      ref.read(mediaNotifierProvider.notifier).loadAll();
      ref.read(storageNotifierProvider.notifier).loadRoots();
      await ref.read(offlineModeProvider.notifier).setOfflineMode(false);
      if (!mounted) return;
      Navigator.of(context).pop(true);
      return;
    }

    final authErr = ref.read(authNotifierProvider).errorMessage;
    setState(() {
      _isSubmitting = false;
      _localSuccess = false;
      _localMessage = authErr ?? 'Sign in failed. Check domain URL and credentials.';
    });
  }

  @override
  Widget build(BuildContext context) {
    final connState = ref.watch(serverConnectionProvider);
    final authState = ref.watch(authNotifierProvider);
    final accent = widget.accentColor;

    return AlertDialog(
      title: Row(
        children: [
          Icon(Icons.dns_outlined, color: accent, size: 22),
          const SizedBox(width: 10),
          const Expanded(
            child: Text(
              'Hub Domain & Sign In',
              style: TextStyle(fontSize: 18, fontWeight: FontWeight.bold),
            ),
          ),
          IconButton(
            tooltip: 'Close',
            icon: const Icon(Icons.close, size: 20),
            onPressed: () => Navigator.of(context).pop(false),
          ),
        ],
      ),
      content: SizedBox(
        width: 440,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const Text(
                'Enter one constant domain (Cloudflare Tunnel HTTPS or Tailscale MagicDNS) '
                'so this device stays connected across home Wi-Fi, remote Wi-Fi, and mobile data.',
                style: TextStyle(fontSize: 12, color: Colors.white70),
              ),
              const SizedBox(height: 14),
              TextField(
                controller: _urlController,
                keyboardType: TextInputType.url,
                autocorrect: false,
                decoration: const InputDecoration(
                  labelText: 'Server Domain or URL',
                  hintText: 'https://media.yourdomain.com',
                  border: OutlineInputBorder(),
                  prefixIcon: Icon(Icons.language),
                ),
              ),
              const SizedBox(height: 10),
              Row(
                children: [
                  Expanded(
                    child: OutlinedButton.icon(
                      onPressed: (_isSubmitting || connState.isTesting)
                          ? null
                          : _saveAndTestOnly,
                      icon: (connState.isTesting && _isSubmitting)
                          ? const SizedBox(
                              width: 14,
                              height: 14,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          : const Icon(Icons.network_check, size: 16),
                      label: const Text('Save & Test Domain'),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 16),
              const Divider(),
              const SizedBox(height: 12),
              if (authState.isAuthenticated && authState.account != null) ...[
                Container(
                  padding: const EdgeInsets.all(10),
                  decoration: BoxDecoration(
                    color: Colors.green.withAlpha(30),
                    borderRadius: BorderRadius.circular(8),
                    border: Border.all(color: Colors.green.withAlpha(90)),
                  ),
                  child: Row(
                    children: [
                      const Icon(Icons.verified_user, color: Colors.greenAccent, size: 18),
                      const SizedBox(width: 8),
                      Expanded(
                        child: Text(
                          'Signed in as ${authState.account!.username} (${authState.account!.role.toJson()})',
                          style: const TextStyle(fontSize: 12, fontWeight: FontWeight.w600),
                        ),
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: 12),
              ],
              TextField(
                controller: _usernameController,
                autocorrect: false,
                decoration: const InputDecoration(
                  labelText: 'Username',
                  border: OutlineInputBorder(),
                  prefixIcon: Icon(Icons.person_outline),
                ),
              ),
              const SizedBox(height: 12),
              TextField(
                controller: _passwordController,
                obscureText: _obscurePassword,
                onSubmitted: (_) => _saveDomainAndSignIn(),
                decoration: InputDecoration(
                  labelText: 'Password',
                  border: const OutlineInputBorder(),
                  prefixIcon: const Icon(Icons.lock_outline),
                  suffixIcon: IconButton(
                    icon: Icon(
                      _obscurePassword ? Icons.visibility : Icons.visibility_off,
                    ),
                    onPressed: () => setState(() => _obscurePassword = !_obscurePassword),
                  ),
                ),
              ),
              if (_localMessage != null) ...[
                const SizedBox(height: 12),
                Container(
                  padding: const EdgeInsets.all(10),
                  decoration: BoxDecoration(
                    color: (_localSuccess ? Colors.green : Colors.red).withAlpha(30),
                    borderRadius: BorderRadius.circular(8),
                    border: Border.all(
                      color: (_localSuccess ? Colors.greenAccent : Colors.redAccent)
                          .withAlpha(110),
                    ),
                  ),
                  child: Text(
                    _localMessage!,
                    style: TextStyle(
                      fontSize: 12,
                      color: _localSuccess ? Colors.greenAccent : Colors.redAccent,
                    ),
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
      actions: [
        if (authState.isAuthenticated)
          TextButton(
            onPressed: _isSubmitting
                ? null
                : () async {
                    await ref.read(authNotifierProvider.notifier).logout();
                    if (!context.mounted) return;
                    Navigator.of(context).pop(false);
                  },
            child: const Text('Log Out', style: TextStyle(color: Colors.redAccent)),
          ),
        TextButton(
          onPressed: _isSubmitting ? null : () => Navigator.of(context).pop(false),
          child: const Text('Cancel'),
        ),
        ElevatedButton(
          onPressed: _isSubmitting ? null : _saveDomainAndSignIn,
          style: ElevatedButton.styleFrom(
            backgroundColor: accent,
            foregroundColor: Colors.black,
          ),
          child: _isSubmitting
              ? const SizedBox(
                  width: 16,
                  height: 16,
                  child: CircularProgressIndicator(strokeWidth: 2, color: Colors.black),
                )
              : const Text('Save Domain & Sign In'),
        ),
      ],
    );
  }
}
