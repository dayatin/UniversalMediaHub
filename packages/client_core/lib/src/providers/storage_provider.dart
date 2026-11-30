import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../api/api_client.dart';
import '../models/storage.dart';
import 'providers.dart';

class StorageState {
  final List<StorageRoot> roots;
  final StorageTelemetry? telemetry;
  final Map<String, RootProbeResult> probeResults;
  final bool isLoading;
  final String? errorMessage;

  const StorageState({
    this.roots = const [],
    this.telemetry,
    this.probeResults = const {},
    this.isLoading = false,
    this.errorMessage,
  });

  StorageState copyWith({
    List<StorageRoot>? roots,
    StorageTelemetry? telemetry,
    Map<String, RootProbeResult>? probeResults,
    bool? isLoading,
    String? errorMessage,
    bool clearError = false,
  }) {
    return StorageState(
      roots: roots ?? this.roots,
      telemetry: telemetry ?? this.telemetry,
      probeResults: probeResults ?? this.probeResults,
      isLoading: isLoading ?? this.isLoading,
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }
}

class StorageNotifier extends Notifier<StorageState> {
  ApiClient get apiClient => ref.read(apiClientProvider);

  @override
  StorageState build() {
    return const StorageState();
  }

  Future<void> loadRoots() async {
    state = state.copyWith(isLoading: true, clearError: true);
    try {
      final roots = await apiClient.getRoots();
      final telemetry = await apiClient.getStorageTelemetry();
      state = state.copyWith(
        roots: roots,
        telemetry: telemetry,
        isLoading: false,
      );
    } catch (e) {
      state = state.copyWith(
        isLoading: false,
        errorMessage: e.toString(),
      );
    }
  }

  Future<RootProbeResult?> probeRoot(String rootId) async {
    try {
      final result = await apiClient.probeRoot(rootId);
      final newResults = Map<String, RootProbeResult>.from(state.probeResults);
      newResults[rootId] = result;
      state = state.copyWith(probeResults: newResults);
      return result;
    } catch (e) {
      state = state.copyWith(errorMessage: e.toString());
      return null;
    }
  }
}
