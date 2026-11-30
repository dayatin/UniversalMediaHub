import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../api/api_client.dart';
import '../models/files.dart';
import 'providers.dart';

class FilesState {
  final String? activeRootId;
  final String currentPath;
  final List<FileNode> nodes;
  final bool isLoading;
  final String? errorMessage;

  const FilesState({
    this.activeRootId,
    this.currentPath = '/',
    this.nodes = const [],
    this.isLoading = false,
    this.errorMessage,
  });

  FilesState copyWith({
    String? activeRootId,
    String? currentPath,
    List<FileNode>? nodes,
    bool? isLoading,
    String? errorMessage,
    bool clearError = false,
  }) {
    return FilesState(
      activeRootId: activeRootId ?? this.activeRootId,
      currentPath: currentPath ?? this.currentPath,
      nodes: nodes ?? this.nodes,
      isLoading: isLoading ?? this.isLoading,
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }
}

class FilesNotifier extends Notifier<FilesState> {
  ApiClient get apiClient => ref.read(apiClientProvider);

  @override
  FilesState build() {
    return const FilesState();
  }

  Future<void> selectRoot(String rootId) async {
    state = state.copyWith(activeRootId: rootId, currentPath: '/');
    await refresh();
  }

  Future<void> navigateTo(String path) async {
    state = state.copyWith(currentPath: path);
    await refresh();
  }

  Future<void> navigateUp() async {
    if (state.currentPath == '/' || state.currentPath.isEmpty) return;
    final parts = state.currentPath.split('/').where((p) => p.isNotEmpty).toList();
    if (parts.isNotEmpty) {
      parts.removeLast();
    }
    final parent = parts.isEmpty ? '/' : '/${parts.join('/')}';
    await navigateTo(parent);
  }

  Future<void> refresh() async {
    if (state.activeRootId == null) return;
    state = state.copyWith(isLoading: true, clearError: true);
    try {
      final nodes = await apiClient.browseFiles(
        state.activeRootId!,
        path: state.currentPath,
      );
      state = state.copyWith(nodes: nodes, isLoading: false);
    } catch (e) {
      state = state.copyWith(
        isLoading: false,
        errorMessage: e.toString(),
      );
    }
  }
}
