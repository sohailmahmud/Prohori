import 'package:material_ui/material_ui.dart';

import '../../core/errors.dart';
import '../../core/format.dart';
import '../../data/engine.dart';

class InsightsController extends ChangeNotifier {
  InsightsController(this.engine);
  final ProhoriEngine engine;

  bool _disposed = false;

  @override
  void notifyListeners() {
    if (!_disposed) super.notifyListeners();
  }

  StorageHistoryDto? _history;
  StorageHistoryDto? get history => _history;
  bool _loaded = false;
  bool get loaded => _loaded;
  String? _error;
  String? get error => _error;

  Future<void> refresh() async {
    try {
      _history = await engine.storageHistory(limit: 100);
      _error = null;
    } catch (e) {
      _error = describeError(e);
    }
    _loaded = true;
    notifyListeners();
  }

  /// e.g. "+1.20 GiB since 2026-11-01 10:00 (5 detections)"; null with < 2 runs.
  String? get trendText {
    final d = _history?.detections ?? const [];
    if (d.length < 2) return null;
    final first = d.first.totals.total;
    final last = d.last.totals.total;
    final delta = last - first;
    final sign = delta >= 0 ? '+' : '−';
    return '$sign${formatBytes(delta.abs())} since ${formatTimestamp(d.first.startedAtMs)} '
        '(${countOf(d.length, 'detection')})';
  }

  Future<String> report({required bool redact}) =>
      engine.buildReport(redact: redact);

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}
