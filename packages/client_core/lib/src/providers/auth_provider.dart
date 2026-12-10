import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../api/api_client.dart';
import '../cache/cache_repository.dart';
import '../models/auth.dart';
import 'providers.dart';

class AuthState {
  final Account? account;
  final Profile? activeProfile;
  final TokenPair? tokenPair;
  final bool isAuthenticated;
  final bool isLoading;
  final String? errorMessage;
  final bool isBootstrapped;

  const AuthState({
    this.account,
    this.activeProfile,
    this.tokenPair,
    this.isAuthenticated = false,
    this.isLoading = false,
    this.errorMessage,
    this.isBootstrapped = true,
  });

  AuthState copyWith({
    Account? account,
    Profile? activeProfile,
    TokenPair? tokenPair,
    bool? isAuthenticated,
    bool? isLoading,
    String? errorMessage,
    bool? isBootstrapped,
    bool clearError = false,
  }) {
    return AuthState(
      account: account ?? this.account,
      activeProfile: activeProfile ?? this.activeProfile,
      tokenPair: tokenPair ?? this.tokenPair,
      isAuthenticated: isAuthenticated ?? this.isAuthenticated,
      isLoading: isLoading ?? this.isLoading,
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
      isBootstrapped: isBootstrapped ?? this.isBootstrapped,
    );
  }
}

class AuthNotifier extends Notifier<AuthState> {
  ApiClient get apiClient => ref.read(apiClientProvider);
  OfflineCacheRepository get cacheRepository => ref.read(cacheRepositoryProvider);

  @override
  AuthState build() {
    return const AuthState();
  }

  Future<void> initialize() async {
    state = state.copyWith(isLoading: true, clearError: true);
    try {
      final tokens = await cacheRepository.getAuthTokens();
      if (tokens != null) {
        apiClient.setTokens(
          accessToken: tokens.accessToken,
          refreshToken: tokens.refreshToken,
        );

        // Try getting me from API
        try {
          final account = await apiClient.getMe();
          await cacheRepository.saveAccount(account);
          final savedProfileId = await cacheRepository.getActiveProfileId();
          Profile? activeProfile;
          if (savedProfileId != null) {
            activeProfile = account.profiles.cast<Profile?>().firstWhere(
                  (p) => p?.id == savedProfileId,
                  orElse: () => null,
                );
          }
          activeProfile ??= account.profiles.isNotEmpty ? account.profiles.first : null;

          state = state.copyWith(
            account: account,
            activeProfile: activeProfile,
            tokenPair: tokens,
            isAuthenticated: true,
            isLoading: false,
          );
          return;
        } catch (_) {
          // If offline, attempt hydration from offline cache
          final cachedAccount = await cacheRepository.getAccount();
          if (cachedAccount != null) {
            final savedProfileId = await cacheRepository.getActiveProfileId();
            Profile? activeProfile;
            if (savedProfileId != null) {
              activeProfile = cachedAccount.profiles.cast<Profile?>().firstWhere(
                    (p) => p?.id == savedProfileId,
                    orElse: () => null,
                  );
            }
            activeProfile ??=
                cachedAccount.profiles.isNotEmpty ? cachedAccount.profiles.first : null;

            state = state.copyWith(
              account: cachedAccount,
              activeProfile: activeProfile,
              tokenPair: tokens,
              isAuthenticated: true,
              isLoading: false,
            );
            return;
          }
        }
      }

      // Check bootstrap status
      try {
        final status = await apiClient.getBootstrapStatus();
        state = state.copyWith(
          isBootstrapped: status.isBootstrapped,
          isLoading: false,
          isAuthenticated: false,
        );
      } catch (_) {
        state = state.copyWith(isLoading: false, isAuthenticated: false);
      }
    } catch (e) {
      state = state.copyWith(
        isLoading: false,
        errorMessage: e.toString(),
      );
    }
  }

  Future<bool> login(String username, String password) async {
    state = state.copyWith(isLoading: true, clearError: true);
    try {
      final tokens = await apiClient.login(username: username, password: password);
      await cacheRepository.saveAuthTokens(tokens);

      final account = await apiClient.getMe();
      await cacheRepository.saveAccount(account);

      final profile = account.profiles.isNotEmpty ? account.profiles.first : null;
      if (profile != null) {
        await cacheRepository.saveActiveProfileId(profile.id);
      }

      state = state.copyWith(
        account: account,
        activeProfile: profile,
        tokenPair: tokens,
        isAuthenticated: true,
        isLoading: false,
      );
      return true;
    } catch (e) {
      state = state.copyWith(
        isLoading: false,
        errorMessage: e.toString(),
      );
      return false;
    }
  }

  /// Signs in using a single-use `XXXX-XXXX` Quick-Connect pairing code without typing a password.
  Future<bool> loginWithQuickCode(String code, {String? deviceName}) async {
    state = state.copyWith(isLoading: true, clearError: true);
    try {
      final tokens = await apiClient.claimQuickConnectCode(
        code: code,
        deviceName: deviceName,
      );
      await cacheRepository.saveAuthTokens(tokens);

      final account = await apiClient.getMe();
      await cacheRepository.saveAccount(account);

      final profile = account.profiles.isNotEmpty ? account.profiles.first : null;
      if (profile != null) {
        await cacheRepository.saveActiveProfileId(profile.id);
      }

      state = state.copyWith(
        account: account,
        activeProfile: profile,
        tokenPair: tokens,
        isAuthenticated: true,
        isLoading: false,
      );
      return true;
    } catch (e) {
      state = state.copyWith(
        isLoading: false,
        errorMessage: e.toString(),
      );
      return false;
    }
  }

  Future<bool> bootstrap(String token, String username, String password) async {
    state = state.copyWith(isLoading: true, clearError: true);
    try {
      final tokens = await apiClient.bootstrap(
        bootstrapToken: token,
        username: username,
        password: password,
      );
      await cacheRepository.saveAuthTokens(tokens);

      final account = await apiClient.getMe();
      await cacheRepository.saveAccount(account);

      final profile = account.profiles.isNotEmpty ? account.profiles.first : null;
      if (profile != null) {
        await cacheRepository.saveActiveProfileId(profile.id);
      }

      state = state.copyWith(
        account: account,
        activeProfile: profile,
        tokenPair: tokens,
        isAuthenticated: true,
        isBootstrapped: true,
        isLoading: false,
      );
      return true;
    } catch (e) {
      state = state.copyWith(
        isLoading: false,
        errorMessage: e.toString(),
      );
      return false;
    }
  }

  Future<bool> switchProfile(String profileId, {String? pin}) async {
    if (state.account == null) return false;
    final target = state.account!.profiles.cast<Profile?>().firstWhere(
          (p) => p?.id == profileId,
          orElse: () => null,
        );
    if (target == null) return false;

    state = state.copyWith(isLoading: true, clearError: true);
    try {
      final newTokens = await apiClient.switchProfile(profileId: profileId, pin: pin);
      await cacheRepository.saveAuthTokens(newTokens);
      await cacheRepository.saveActiveProfileId(profileId);

      state = state.copyWith(
        activeProfile: target,
        tokenPair: newTokens,
        isLoading: false,
      );
      return true;
    } catch (e) {
      state = state.copyWith(
        isLoading: false,
        errorMessage: e.toString(),
      );
      return false;
    }
  }

  Future<void> logout() async {
    state = state.copyWith(isLoading: true);
    await apiClient.logout();
    await cacheRepository.clearAuthTokens();
    await cacheRepository.clearAccount();
    state = const AuthState();
  }
}
