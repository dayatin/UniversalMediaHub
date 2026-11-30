import 'dart:async';
import 'dart:math';

enum TransferDirection {
  upload,
  download,
}

enum TransferPriority {
  low,
  normal,
  high;

  int get weight {
    switch (this) {
      case TransferPriority.high:
        return 3;
      case TransferPriority.normal:
        return 2;
      case TransferPriority.low:
        return 1;
    }
  }
}

enum TransferTaskStatus {
  pending,
  running,
  paused,
  completed,
  failed,
  cancelled,
}

class TransferQueueItem {
  final String taskId;
  final TransferDirection direction;
  final String rootId;
  final String path;
  final int totalBytes;
  final int transferredBytes;
  final TransferPriority priority;
  final TransferTaskStatus status;
  final double speedBytesPerSec;
  final DateTime createdAt;
  final String? errorMessage;

  const TransferQueueItem({
    required this.taskId,
    required this.direction,
    required this.rootId,
    required this.path,
    required this.totalBytes,
    this.transferredBytes = 0,
    this.priority = TransferPriority.normal,
    this.status = TransferTaskStatus.pending,
    this.speedBytesPerSec = 0.0,
    required this.createdAt,
    this.errorMessage,
  });

  double get fraction => totalBytes > 0 ? (transferredBytes / totalBytes).clamp(0.0, 1.0) : 0.0;
  bool get isActive => status == TransferTaskStatus.running;
  bool get isDone => status == TransferTaskStatus.completed || status == TransferTaskStatus.failed || status == TransferTaskStatus.cancelled;

  TransferQueueItem copyWith({
    String? taskId,
    TransferDirection? direction,
    String? rootId,
    String? path,
    int? totalBytes,
    int? transferredBytes,
    TransferPriority? priority,
    TransferTaskStatus? status,
    double? speedBytesPerSec,
    DateTime? createdAt,
    String? errorMessage,
  }) {
    return TransferQueueItem(
      taskId: taskId ?? this.taskId,
      direction: direction ?? this.direction,
      rootId: rootId ?? this.rootId,
      path: path ?? this.path,
      totalBytes: totalBytes ?? this.totalBytes,
      transferredBytes: transferredBytes ?? this.transferredBytes,
      priority: priority ?? this.priority,
      status: status ?? this.status,
      speedBytesPerSec: speedBytesPerSec ?? this.speedBytesPerSec,
      createdAt: createdAt ?? this.createdAt,
      errorMessage: errorMessage ?? this.errorMessage,
    );
  }
}

class TransferQueueManager {
  final int maxConcurrentTransfers;
  int? bandwidthLimitBytesPerSec;

  final Map<String, TransferQueueItem> _items = {};
  final StreamController<List<TransferQueueItem>> _queueController =
      StreamController<List<TransferQueueItem>>.broadcast();

  TransferQueueManager({
    this.maxConcurrentTransfers = 3,
    this.bandwidthLimitBytesPerSec,
  });

  Stream<List<TransferQueueItem>> get queueStream => _queueController.stream;
  List<TransferQueueItem> get items => _items.values.toList();
  List<TransferQueueItem> get activeTransfers =>
      _items.values.where((item) => item.isActive).toList();

  void enqueue(TransferQueueItem item) {
    _items[item.taskId] = item;
    _dispatchNext();
    _notify();
  }

  void pauseTransfer(String taskId) {
    final item = _items[taskId];
    if (item != null && (item.status == TransferTaskStatus.running || item.status == TransferTaskStatus.pending)) {
      _items[taskId] = item.copyWith(status: TransferTaskStatus.paused, speedBytesPerSec: 0.0);
      _dispatchNext();
      _notify();
    }
  }

  void resumeTransfer(String taskId) {
    final item = _items[taskId];
    if (item != null && item.status == TransferTaskStatus.paused) {
      _items[taskId] = item.copyWith(status: TransferTaskStatus.pending);
      _dispatchNext();
      _notify();
    }
  }

  void cancelTransfer(String taskId) {
    final item = _items[taskId];
    if (item != null && !item.isDone) {
      _items[taskId] = item.copyWith(status: TransferTaskStatus.cancelled, speedBytesPerSec: 0.0);
      _dispatchNext();
      _notify();
    }
  }

  void pauseAll() {
    for (final taskId in _items.keys) {
      final item = _items[taskId]!;
      if (item.status == TransferTaskStatus.running || item.status == TransferTaskStatus.pending) {
        _items[taskId] = item.copyWith(status: TransferTaskStatus.paused, speedBytesPerSec: 0.0);
      }
    }
    _notify();
  }

  void resumeAll() {
    for (final taskId in _items.keys) {
      final item = _items[taskId]!;
      if (item.status == TransferTaskStatus.paused) {
        _items[taskId] = item.copyWith(status: TransferTaskStatus.pending);
      }
    }
    _dispatchNext();
    _notify();
  }

  void updateProgress(String taskId, {required int transferredBytes, double speedBytesPerSec = 0.0}) {
    final item = _items[taskId];
    if (item != null) {
      final isComplete = transferredBytes >= item.totalBytes && item.totalBytes > 0;
      _items[taskId] = item.copyWith(
        transferredBytes: transferredBytes,
        speedBytesPerSec: isComplete ? 0.0 : speedBytesPerSec,
        status: isComplete ? TransferTaskStatus.completed : item.status,
      );
      if (isComplete) {
        _dispatchNext();
      }
      _notify();
    }
  }

  void markCompleted(String taskId) {
    final item = _items[taskId];
    if (item != null) {
      _items[taskId] = item.copyWith(
        status: TransferTaskStatus.completed,
        transferredBytes: item.totalBytes,
        speedBytesPerSec: 0.0,
      );
      _dispatchNext();
      _notify();
    }
  }

  void markFailed(String taskId, String error) {
    final item = _items[taskId];
    if (item != null) {
      _items[taskId] = item.copyWith(
        status: TransferTaskStatus.failed,
        speedBytesPerSec: 0.0,
        errorMessage: error,
      );
      _dispatchNext();
      _notify();
    }
  }

  void setBandwidthLimit(int? bytesPerSec) {
    bandwidthLimitBytesPerSec = bytesPerSec;
    _notify();
  }

  void _dispatchNext() {
    final activeCount = _items.values.where((item) => item.isActive).length;
    var availableSlots = maxConcurrentTransfers - activeCount;

    final pending = _items.values
        .where((item) => item.status == TransferTaskStatus.pending)
        .toList();

    // Sort pending items by priority (high > normal > low), then by creation date
    pending.sort((a, b) {
      final pComp = b.priority.weight.compareTo(a.priority.weight);
      if (pComp != 0) return pComp;
      return a.createdAt.compareTo(b.createdAt);
    });

    // If slots are full but pending has higher priority than a running task, preempt lowest running task
    if (availableSlots <= 0 && pending.isNotEmpty) {
      final running = _items.values
          .where((item) => item.status == TransferTaskStatus.running)
          .toList();
      running.sort((a, b) => a.priority.weight.compareTo(b.priority.weight));

      if (running.isNotEmpty && pending.first.priority.weight > running.first.priority.weight) {
        final lowest = running.first;
        _items[lowest.taskId] = lowest.copyWith(status: TransferTaskStatus.pending, speedBytesPerSec: 0.0);
        availableSlots++;
      }
    }

    if (availableSlots <= 0) return;

    for (int i = 0; i < min(availableSlots, pending.length); i++) {
      final target = pending[i];
      _items[target.taskId] = target.copyWith(status: TransferTaskStatus.running);
    }
  }

  void _notify() {
    if (!_queueController.isClosed) {
      _queueController.add(_items.values.toList());
    }
  }

  void dispose() {
    _queueController.close();
  }
}
