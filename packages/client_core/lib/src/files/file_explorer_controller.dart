import 'dart:async';
import '../api/api_client.dart';
import '../models/files.dart';

enum FileSortField {
  name,
  size,
  modified,
  type,
}

enum FileSortOrder {
  ascending,
  descending,
}

enum FileExplorerViewMode {
  list,
  grid,
}

class BreadcrumbItem {
  final String label;
  final String path;

  const BreadcrumbItem({required this.label, required this.path});
}

class FileExplorerState {
  final String rootId;
  final String currentPath;
  final List<BreadcrumbItem> breadcrumbs;
  final List<FileNode> entries;
  final List<FileNode> filteredEntries;
  final Set<String> selectedPaths;
  final String searchQuery;
  final FileSortField sortField;
  final FileSortOrder sortOrder;
  final FileExplorerViewMode viewMode;
  final bool isLoading;
  final String? errorMessage;

  const FileExplorerState({
    required this.rootId,
    required this.currentPath,
    required this.breadcrumbs,
    required this.entries,
    required this.filteredEntries,
    required this.selectedPaths,
    required this.searchQuery,
    required this.sortField,
    required this.sortOrder,
    required this.viewMode,
    required this.isLoading,
    this.errorMessage,
  });

  bool get hasSelection => selectedPaths.isNotEmpty;
  int get selectedCount => selectedPaths.length;
  bool get canNavigateUp => currentPath != '/' && currentPath.isNotEmpty;

  FileExplorerState copyWith({
    String? rootId,
    String? currentPath,
    List<BreadcrumbItem>? breadcrumbs,
    List<FileNode>? entries,
    List<FileNode>? filteredEntries,
    Set<String>? selectedPaths,
    String? searchQuery,
    FileSortField? sortField,
    FileSortOrder? sortOrder,
    FileExplorerViewMode? viewMode,
    bool? isLoading,
    String? errorMessage,
  }) {
    return FileExplorerState(
      rootId: rootId ?? this.rootId,
      currentPath: currentPath ?? this.currentPath,
      breadcrumbs: breadcrumbs ?? this.breadcrumbs,
      entries: entries ?? this.entries,
      filteredEntries: filteredEntries ?? this.filteredEntries,
      selectedPaths: selectedPaths ?? this.selectedPaths,
      searchQuery: searchQuery ?? this.searchQuery,
      sortField: sortField ?? this.sortField,
      sortOrder: sortOrder ?? this.sortOrder,
      viewMode: viewMode ?? this.viewMode,
      isLoading: isLoading ?? this.isLoading,
      errorMessage: errorMessage,
    );
  }
}

class FileExplorerController {
  final ApiClient apiClient;
  final String initialRootId;
  final String initialPath;

  late FileExplorerState _state;
  final StreamController<FileExplorerState> _stateController =
      StreamController<FileExplorerState>.broadcast();

  FileExplorerController({
    required this.apiClient,
    required this.initialRootId,
    this.initialPath = '/',
  }) {
    _state = FileExplorerState(
      rootId: initialRootId,
      currentPath: initialPath,
      breadcrumbs: _computeBreadcrumbs(initialPath),
      entries: const [],
      filteredEntries: const [],
      selectedPaths: const {},
      searchQuery: '',
      sortField: FileSortField.name,
      sortOrder: FileSortOrder.ascending,
      viewMode: FileExplorerViewMode.list,
      isLoading: false,
    );
  }

  Stream<FileExplorerState> get stateStream => _stateController.stream;
  FileExplorerState get state => _state;

  Future<void> loadDirectory({String? rootId, String? path}) async {
    final targetRootId = rootId ?? _state.rootId;
    final targetPath = path ?? _state.currentPath;

    _updateState(_state.copyWith(
      rootId: targetRootId,
      currentPath: targetPath,
      breadcrumbs: _computeBreadcrumbs(targetPath),
      selectedPaths: const {},
      isLoading: true,
      errorMessage: null,
    ));

    try {
      final entries = await apiClient.browseFiles(targetRootId, path: targetPath);
      final filtered = _applyFilterAndSort(entries, _state.searchQuery, _state.sortField, _state.sortOrder);

      _updateState(_state.copyWith(
        entries: entries,
        filteredEntries: filtered,
        isLoading: false,
      ));
    } catch (e) {
      _updateState(_state.copyWith(
        isLoading: false,
        errorMessage: e.toString(),
      ));
    }
  }

  Future<void> navigateUp() async {
    if (!_state.canNavigateUp) return;

    final normalized = _state.currentPath.replaceAll(r'\', '/');
    final segments = normalized.split('/').where((s) => s.isNotEmpty).toList();
    if (segments.isNotEmpty) {
      segments.removeLast();
    }
    final parentPath = segments.isEmpty ? '/' : '/${segments.join('/')}';
    await loadDirectory(path: parentPath);
  }

  void setSearchQuery(String query) {
    final filtered = _applyFilterAndSort(_state.entries, query, _state.sortField, _state.sortOrder);
    _updateState(_state.copyWith(
      searchQuery: query,
      filteredEntries: filtered,
    ));
  }

  void setSorting(FileSortField field, {FileSortOrder? order}) {
    final newOrder = order ??
        (_state.sortField == field && _state.sortOrder == FileSortOrder.ascending
            ? FileSortOrder.descending
            : FileSortOrder.ascending);

    final filtered = _applyFilterAndSort(_state.entries, _state.searchQuery, field, newOrder);
    _updateState(_state.copyWith(
      sortField: field,
      sortOrder: newOrder,
      filteredEntries: filtered,
    ));
  }

  void setViewMode(FileExplorerViewMode mode) {
    _updateState(_state.copyWith(viewMode: mode));
  }

  void toggleSelection(String filePath) {
    final newSet = Set<String>.from(_state.selectedPaths);
    if (newSet.contains(filePath)) {
      newSet.remove(filePath);
    } else {
      newSet.add(filePath);
    }
    _updateState(_state.copyWith(selectedPaths: newSet));
  }

  void selectAll() {
    final allPaths = _state.filteredEntries.map((e) => e.path).toSet();
    _updateState(_state.copyWith(selectedPaths: allPaths));
  }

  void clearSelection() {
    _updateState(_state.copyWith(selectedPaths: const {}));
  }

  Future<void> createFolder(String name) async {
    final newPath = _joinPath(_state.currentPath, name);
    await apiClient.createDirectory(_state.rootId, newPath);
    await loadDirectory();
  }

  Future<void> renameItem(String oldPath, String newName) async {
    final parent = _state.currentPath;
    final newPath = _joinPath(parent, newName);
    await apiClient.renameEntry(_state.rootId, oldPath, newPath);
    await loadDirectory();
  }

  Future<void> deleteSelected() async {
    for (final path in _state.selectedPaths) {
      await apiClient.deleteEntry(_state.rootId, path);
    }
    await loadDirectory();
  }

  static List<BreadcrumbItem> _computeBreadcrumbs(String path) {
    final crumbs = <BreadcrumbItem>[
      const BreadcrumbItem(label: 'Root', path: '/'),
    ];

    final normalized = path.replaceAll(r'\', '/');
    final segments = normalized.split('/').where((s) => s.isNotEmpty).toList();

    String currentAccum = '';
    for (final seg in segments) {
      currentAccum = '$currentAccum/$seg';
      crumbs.add(BreadcrumbItem(label: seg, path: currentAccum));
    }
    return crumbs;
  }

  static List<FileNode> _applyFilterAndSort(
    List<FileNode> entries,
    String query,
    FileSortField field,
    FileSortOrder order,
  ) {
    var result = List<FileNode>.from(entries);

    if (query.trim().isNotEmpty) {
      final q = query.toLowerCase().trim();
      result = result.where((e) => e.name.toLowerCase().contains(q)).toList();
    }

    result.sort((a, b) {
      // Directories always come first
      if (a.isDirectory && !b.isDirectory) return -1;
      if (!a.isDirectory && b.isDirectory) return 1;

      int comparison;
      switch (field) {
        case FileSortField.name:
          comparison = a.name.toLowerCase().compareTo(b.name.toLowerCase());
          break;
        case FileSortField.size:
          comparison = a.sizeBytes.compareTo(b.sizeBytes);
          break;
        case FileSortField.modified:
          comparison = a.modifiedAt.compareTo(b.modifiedAt);
          break;
        case FileSortField.type:
          final extA = a.name.contains('.') ? a.name.split('.').last : '';
          final extB = b.name.contains('.') ? b.name.split('.').last : '';
          comparison = extA.toLowerCase().compareTo(extB.toLowerCase());
          break;
      }

      return order == FileSortOrder.ascending ? comparison : -comparison;
    });

    return result;
  }

  static String _joinPath(String base, String segment) {
    if (base == '/' || base.isEmpty) {
      return '/$segment';
    }
    return '$base/$segment';
  }

  void _updateState(FileExplorerState newState) {
    _state = newState;
    if (!_stateController.isClosed) {
      _stateController.add(newState);
    }
  }

  void dispose() {
    _stateController.close();
  }
}
