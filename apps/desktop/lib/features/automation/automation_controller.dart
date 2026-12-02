import 'package:material_ui/material_ui.dart';

import '../../core/errors.dart';
import '../../data/engine.dart';

class AutomationController extends ChangeNotifier {
  AutomationController(this.engine);
  final ProhoriEngine engine;

  bool _disposed = false;

  @override
  void notifyListeners() {
    if (!_disposed) super.notifyListeners();
  }

  ScheduleDto? _schedule;
  ScheduleDto? get schedule => _schedule;
  List<UserRuleDto> _rules = const [];
  List<UserRuleDto> get rules => _rules;
  bool _loaded = false;
  bool get loaded => _loaded;
  String? _error;

  /// The last refusal or failure, e.g. why a review rule was not accepted.
  String? get error => _error;

  Future<void> refresh() async {
    try {
      _schedule = await engine.getSchedule();
      _rules = await engine.listUserRules();
      _error = null;
    } catch (e) {
      _error = describeError(e);
    }
    _loaded = true;
    notifyListeners();
  }

  Future<void> _guard(Future<void> Function() op) async {
    try {
      await op();
      _error = null;
    } catch (e) {
      _error = describeError(e);
    }
    notifyListeners();
  }

  Future<void> setInterval(int hours) => _guard(() async {
    _schedule = await engine.setSchedule(
      detectionIntervalHours: hours,
      scanRoots: _schedule?.scanRoots ?? const [],
    );
  });

  Future<void> addScanRoot(String path) => _guard(() async {
    final roots = [...?_schedule?.scanRoots];
    if (!roots.contains(path)) roots.add(path);
    _schedule = await engine.setSchedule(
      detectionIntervalHours: _schedule?.detectionIntervalHours ?? 0,
      scanRoots: roots,
    );
  });

  Future<void> removeScanRoot(String path) => _guard(() async {
    _schedule = await engine.setSchedule(
      detectionIntervalHours: _schedule?.detectionIntervalHours ?? 0,
      scanRoots: [...?_schedule?.scanRoots]..remove(path),
    );
  });

  /// Returns true when the rule was accepted.
  Future<bool> addRule(String path, UserRuleKindDto kind, String note) async {
    var ok = false;
    await _guard(() async {
      await engine.addUserRule(path: path, kind: kind, note: note);
      _rules = await engine.listUserRules();
      ok = true;
    });
    return ok;
  }

  Future<void> deleteRule(int id) => _guard(() async {
    await engine.deleteUserRule(id);
    _rules = await engine.listUserRules();
  });

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}
