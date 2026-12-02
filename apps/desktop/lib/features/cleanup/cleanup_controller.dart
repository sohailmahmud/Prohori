import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../core/errors.dart';
import '../../data/engine.dart';

enum CleanupPhase { idle, previewing, reviewing, executing, finished, failed }

/// Result of one item after execution.
class ItemResult {
  const ItemResult(this.state, this.detail);
  final CleanupItemStateDto state;
  final String detail;
}

/// Review → approve → execute. Selection rules mirror the engine's, but the
/// engine re-validates everything; the UI cannot authorise anything by itself.
class CleanupController extends ChangeNotifier {
  bool _disposed = false;

  /// Async results that arrive after disposal are dropped.
  @override
  void notifyListeners() {
    if (!_disposed) super.notifyListeners();
  }

  CleanupController(this.engine, {DateTime Function()? clock})
    : _clock = clock ?? DateTime.now;

  final ProhoriEngine engine;
  final DateTime Function() _clock;

  CleanupPhase _phase = CleanupPhase.idle;
  CleanupPhase get phase => _phase;

  CleanupPreviewDto? _preview;
  CleanupPreviewDto? get preview => _preview;

  final Set<int> _selected = {};
  final Set<int> _acknowledged = {};
  Set<int> get selected => Set.unmodifiable(_selected);
  Set<int> get acknowledged => Set.unmodifiable(_acknowledged);

  final Map<int, ItemResult> _results = {};
  Map<int, ItemResult> get results => Map.unmodifiable(_results);

  CleanupEvent? _summary;
  CleanupEvent? get summary => _summary;

  String? _error;
  String? get error => _error;

  int? _operationId;
  StreamSubscription<CleanupEvent>? _sub;

  /// Called after an operation completes (e.g. to refresh Quarantine).
  VoidCallback? onOperationFinished;

  bool get isExpired {
    final p = _preview;
    return p != null && _clock().millisecondsSinceEpoch >= p.expiresAtMs;
  }

  Iterable<CleanupCandidateDto> get selectedCandidates =>
      (_preview?.candidates ?? const []).where((c) => _selected.contains(c.id));

  int get selectedBytes =>
      selectedCandidates.fold(0, (sum, c) => sum + (c.logicalBytes ?? 0));

  bool canSelect(CleanupCandidateDto c) =>
      c.blockers.isEmpty &&
      (!c.requiresAcknowledgement || _acknowledged.contains(c.id));

  bool get canApprove =>
      _phase == CleanupPhase.reviewing && _selected.isNotEmpty && !isExpired;

  Future<void> review() async {
    if (_phase == CleanupPhase.executing || _phase == CleanupPhase.previewing) {
      return;
    }
    _phase = CleanupPhase.previewing;
    _error = null;
    _results.clear();
    _summary = null;
    notifyListeners();
    try {
      final p = await engine.prepareCleanupPreview();
      _preview = p;
      _selected
        ..clear()
        ..addAll(
          p.candidates.where((c) => c.selectedByDefault).map((c) => c.id),
        );
      _acknowledged.clear();
      _phase = CleanupPhase.reviewing;
    } catch (e) {
      _error = describeError(e);
      _phase = CleanupPhase.failed;
    }
    notifyListeners();
  }

  void setAcknowledged(int id, bool value) {
    if (_phase != CleanupPhase.reviewing) return;
    if (value) {
      _acknowledged.add(id);
    } else {
      _acknowledged.remove(id);
      _selected.remove(id);
    }
    notifyListeners();
  }

  void setSelected(int id, bool value) {
    if (_phase != CleanupPhase.reviewing) return;
    final c = _preview?.candidates.where((c) => c.id == id).firstOrNull;
    if (c == null) return;
    if (value && !canSelect(c)) return;
    value ? _selected.add(id) : _selected.remove(id);
    notifyListeners();
  }

  /// Requires the explicit "quarantine is not a backup" confirmation.
  Future<void> execute({required bool understandsQuarantineIsNotBackup}) async {
    final p = _preview;
    if (p == null || !canApprove) return;
    _phase = CleanupPhase.executing;
    _error = null;
    notifyListeners();
    await _sub?.cancel();
    _sub = engine
        .executeCleanup(
          previewId: p.previewId,
          itemIds: _selected.toList()..sort(),
          acknowledgedIds: _acknowledged.where(_selected.contains).toList()
            ..sort(),
          understandsQuarantineIsNotBackup: understandsQuarantineIsNotBackup,
        )
        .listen(
          _onEvent,
          onError: (Object e) {
            _error = describeError(e);
            _phase = CleanupPhase.failed;
            notifyListeners();
          },
          onDone: () {
            if (_phase == CleanupPhase.executing) {
              _error = 'The operation ended without a result. Check Quarantine before retrying.';
              _phase = CleanupPhase.failed;
              notifyListeners();
            }
          },
        );
  }

  void _onEvent(CleanupEvent e) {
    switch (e.kind) {
      case CleanupEventKind.started:
        _operationId = e.operationId;
      case CleanupEventKind.itemFinished:
        final id = e.candidateId;
        final st = e.itemState;
        if (id != null && st != null) {
          _results[id] = ItemResult(st, e.detail ?? '');
        }
      case CleanupEventKind.completed:
        _summary = e;
        _phase = CleanupPhase.finished;
        onOperationFinished?.call();
    }
    notifyListeners();
  }

  void cancel() {
    final id = _operationId;
    if (_phase == CleanupPhase.executing && id != null) {
      engine.cancelCleanup(id);
    }
  }

  @override
  void dispose() {
    _disposed = true;
    _sub?.cancel();
    super.dispose();
  }
}
