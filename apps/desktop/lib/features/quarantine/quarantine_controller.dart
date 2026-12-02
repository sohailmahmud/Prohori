import 'package:material_ui/material_ui.dart';

import '../../core/errors.dart';
import '../../data/engine.dart';

class QuarantineController extends ChangeNotifier {
  bool _disposed = false;

  /// Async results that arrive after disposal are dropped.
  @override
  void notifyListeners() {
    if (!_disposed) super.notifyListeners();
  }

  QuarantineController(this.engine);

  final ProhoriEngine engine;

  List<QuarantineItemDto> _items = const [];
  List<QuarantineItemDto> get items => _items;

  bool _loaded = false;
  bool get loaded => _loaded;

  bool _busy = false;
  bool get busy => _busy;

  String? _error;
  String? get error => _error;

  List<ItemOutcomeDto> _lastOutcomes = const [];
  List<ItemOutcomeDto> get lastOutcomes => _lastOutcomes;

  final Set<int> _selected = {};
  Set<int> get selected => Set.unmodifiable(_selected);

  int get totalBytes => _items
      .where((i) => i.state == CleanupItemStateDto.quarantined)
      .fold(0, (s, i) => s + i.logicalBytes);

  Future<void> refresh() async {
    try {
      _items = await engine.listQuarantine();
      _error = null;
    } catch (e) {
      _error = describeError(e);
    }
    _selected.removeWhere((id) => !_items.any((i) => i.id == id));
    _loaded = true;
    notifyListeners();
  }

  void setSelected(int id, bool value) {
    value ? _selected.add(id) : _selected.remove(id);
    notifyListeners();
  }

  Future<void> restore(RestoreConflictPolicyDto policy) =>
      _run(() => engine.restoreQuarantined(_selected.toList(), policy));

  Future<void> purge(String confirmation) =>
      _run(() => engine.purgeQuarantined(_selected.toList(), confirmation));

  Future<void> _run(Future<List<ItemOutcomeDto>> Function() op) async {
    if (_busy || _selected.isEmpty) return;
    _busy = true;
    _error = null;
    notifyListeners();
    try {
      _lastOutcomes = await op();
      _selected.clear();
    } catch (e) {
      _error = describeError(e);
    }
    _busy = false;
    await refresh();
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}
