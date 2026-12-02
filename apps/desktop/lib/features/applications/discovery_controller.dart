import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/engine.dart';

enum DiscoveryPhase { idle, running, cancelling, finished, failed }

/// Runs application discovery and holds the latest completed result.
class DiscoveryController extends ChangeNotifier {
  bool _disposed = false;

  /// Async results that arrive after disposal are dropped.
  @override
  void notifyListeners() {
    if (!_disposed) super.notifyListeners();
  }

  DiscoveryController(this.engine);

  final ProhoriEngine engine;

  DiscoveryPhase _phase = DiscoveryPhase.idle;
  DiscoveryPhase get phase => _phase;

  DiscoveryReportDto? _report;
  DiscoveryReportDto? get report => _report;

  bool _loaded = false;

  /// Whether the stored result has been loaded (or failed to load).
  bool get loaded => _loaded;

  int _done = 0;
  int _total = 0;
  String? _current;
  int get done => _done;
  int get total => _total;
  String? get currentPath => _current;

  String? _error;
  String? get error => _error;
  String? _warning;
  String? get warning => _warning;

  int? _runId;

  /// Called after a run completes (e.g. to refresh Insights).
  VoidCallback? onCompleted;
  StreamSubscription<DiscoveryEvent>? _sub;

  bool get isBusy =>
      _phase == DiscoveryPhase.running || _phase == DiscoveryPhase.cancelling;

  Future<void> loadLatest() async {
    try {
      _report = await engine.latestDiscovery();
    } catch (e) {
      _error = _describe(e);
    }
    _loaded = true;
    notifyListeners();
  }

  Future<void> start() async {
    if (isBusy) return;
    _phase = DiscoveryPhase.running;
    _done = 0;
    _total = 0;
    _current = null;
    _error = null;
    _warning = null;
    _runId = null;
    notifyListeners();
    await _sub?.cancel();
    _sub = engine.startDiscovery().listen(
      _onEvent,
      onError: (Object e) => _fail(_describe(e)),
      onDone: () {
        if (isBusy) _fail('Detection ended without a result.');
      },
    );
  }

  void _onEvent(DiscoveryEvent e) {
    switch (e.kind) {
      case DiscoveryEventKind.started:
        _runId = e.runId;
        if (_phase == DiscoveryPhase.cancelling) {
          engine.cancelDiscovery(e.runId);
        }
      case DiscoveryEventKind.progress:
        _done = e.done;
        _total = e.total;
        _current = e.currentPath;
      case DiscoveryEventKind.completed:
        final r = e.report;
        _warning = e.persistenceWarning;
        _phase = DiscoveryPhase.finished;
        onCompleted?.call();
        // A cancelled run is partial: keep showing the last complete result.
        if (r != null && r.status == ScanStatusDto.completed) {
          _report = r;
        } else {
          _warning =
              'Detection was cancelled; showing the last complete result.';
        }
      case DiscoveryEventKind.failed:
        _fail(e.error ?? 'Detection failed.');
        return;
    }
    notifyListeners();
  }

  void cancel() {
    if (_phase != DiscoveryPhase.running) return;
    _phase = DiscoveryPhase.cancelling;
    final id = _runId;
    if (id != null) engine.cancelDiscovery(id);
    notifyListeners();
  }

  void _fail(String message) {
    _error = message;
    _phase = DiscoveryPhase.failed;
    notifyListeners();
  }

  static String _describe(Object e) {
    final s = e.toString();
    const prefix = 'AnyhowException(';
    if (s.startsWith(prefix) && s.endsWith(')')) {
      return s.substring(prefix.length, s.length - 1).split('\n').first;
    }
    return s;
  }

  @override
  void dispose() {
    _disposed = true;
    final id = _runId;
    if (isBusy && id != null) engine.cancelDiscovery(id);
    _sub?.cancel();
    super.dispose();
  }
}
