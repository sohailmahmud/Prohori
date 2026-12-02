import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/engine.dart';

enum ScanPhase { idle, starting, running, cancelling, finished, failed }

/// Owns the lifecycle of one scan at a time plus the scan history.
///
/// All values shown in the UI come from engine events or the stored history;
/// nothing here estimates or invents numbers.
class ScanController extends ChangeNotifier {
  bool _disposed = false;

  /// Async results that arrive after disposal are dropped.
  @override
  void notifyListeners() {
    if (!_disposed) super.notifyListeners();
  }

  ScanController(this.engine);

  final ProhoriEngine engine;

  ScanPhase _phase = ScanPhase.idle;
  ScanPhase get phase => _phase;

  String? _selectedPath;
  String? get selectedPath => _selectedPath;

  bool stayOnFilesystem = true;

  int? _sessionId;
  ScanProgressDto? _progress;
  ScanProgressDto? get progress => _progress;

  ScanReportDto? _report;

  /// The report currently shown: the last finished scan, or one opened from history.
  ScanReportDto? get report => _report;

  String? _error;
  String? get error => _error;

  String? _warning;

  /// Non-fatal message, e.g. the report could not be saved to history.
  String? get warning => _warning;

  List<ScanSessionDto> _history = const [];
  List<ScanSessionDto> get history => _history;

  bool _historyLoaded = false;
  bool get historyLoaded => _historyLoaded;

  String? _historyError;
  String? get historyError => _historyError;

  StreamSubscription<ScanEvent>? _sub;

  /// Called after a scan completes (e.g. to refresh Insights).
  VoidCallback? onFinished;

  bool get isBusy =>
      _phase == ScanPhase.starting ||
      _phase == ScanPhase.running ||
      _phase == ScanPhase.cancelling;

  void selectPath(String? path) {
    if (isBusy) return;
    _selectedPath = path;
    _error = null;
    notifyListeners();
  }

  void setStayOnFilesystem(bool value) {
    if (isBusy) return;
    stayOnFilesystem = value;
    notifyListeners();
  }

  Future<void> start() async {
    final path = _selectedPath;
    if (path == null || isBusy) return;
    _phase = ScanPhase.starting;
    _progress = null;
    _error = null;
    _warning = null;
    _sessionId = null;
    notifyListeners();

    final request = ScanRequest(
      rootPath: path,
      concurrency: null,
      stayOnFilesystem: stayOnFilesystem,
      topFiles: 50,
      topDirs: 50,
    );
    await _sub?.cancel();
    _sub = engine
        .startScan(request)
        .listen(
          _onEvent,
          onError: (Object e) => _fail(_describe(e)),
          onDone: () {
            if (isBusy) _fail('The scan ended without a result.');
          },
        );
  }

  void _onEvent(ScanEvent e) {
    switch (e.kind) {
      case ScanEventKind.started:
        _sessionId = e.sessionId;
        // A cancel pressed before the session id arrived is applied now.
        if (_phase == ScanPhase.cancelling) {
          engine.cancelScan(e.sessionId);
        } else {
          _phase = ScanPhase.running;
        }
      case ScanEventKind.progress:
        _progress = e.progress;
      case ScanEventKind.completed:
        _report = e.report;
        _warning = e.persistenceWarning;
        _phase = ScanPhase.finished;
        unawaited(refreshHistory());
        onFinished?.call();
      case ScanEventKind.failed:
        _fail(e.error ?? 'The scan failed.');
        unawaited(refreshHistory());
        return;
    }
    notifyListeners();
  }

  void _fail(String message) {
    _error = message;
    _phase = ScanPhase.failed;
    notifyListeners();
  }

  void cancel() {
    if (_phase != ScanPhase.running && _phase != ScanPhase.starting) return;
    _phase = ScanPhase.cancelling;
    final id = _sessionId;
    if (id != null) engine.cancelScan(id);
    notifyListeners();
  }

  Future<void> refreshHistory() async {
    try {
      _history = await engine.listScans(limit: 20);
      _historyError = null;
    } catch (e) {
      _historyError = _describe(e);
    }
    _historyLoaded = true;
    notifyListeners();
  }

  Future<void> openFromHistory(int sessionId) async {
    if (isBusy) return;
    try {
      _report = await engine.loadScan(sessionId);
      _error = null;
      _warning = null;
      _phase = ScanPhase.finished;
    } catch (e) {
      _error = _describe(e);
    }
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
    final id = _sessionId;
    if (isBusy && id != null) engine.cancelScan(id);
    _sub?.cancel();
    super.dispose();
  }
}
