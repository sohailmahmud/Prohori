// End-to-end detection: real UI + bridge + detectors + classifier + SQLite.
//
// SAFETY: detection reads the process's HOME. This test refuses to run unless
// HOME is a disposable fake home (a temp directory whose name contains
// "prohori-fake-home"), and builds synthetic tool layouts inside it.
//
// Run: HOME=$(mktemp -d -t prohori-fake-home.XXXXXX) flutter test integration_test/discovery_flow_test.dart -d linux
// (scripts/check.sh --integration does this, preserving toolchain locations.)

import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:prohori/app/app.dart';
import 'package:prohori/data/rust_engine.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  final home = Platform.environment['HOME'] ?? '';
  final isFakeHome = home.contains('prohori-fake-home');

  Future<void> write(String rel, int len) async {
    final f = File('$home/$rel');
    await f.parent.create(recursive: true);
    await f.writeAsBytes(List.filled(len, 1));
  }

  testWidgets('detects synthetic tool data and classifies it conservatively', (
    tester,
  ) async {
    await write('.claude/settings.json', 100);
    await write('.claude/projects/-work-app/session.jsonl', 5000);
    await write('.claude/cache/changelog.md', 300);
    await write('.claude/debug/s.txt', 700);
    await write('.claude.json', 50);
    await write('.codex/auth.json', 40);
    await write('.codex/sessions/2026/11/29/r.jsonl', 2000);
    await write('.config/Cursor/User/globalStorage/state.vscdb', 9000);
    await write('.config/Cursor/Cache/data_0', 600);
    final before = _snapshot(home);

    final data = await Directory.systemTemp.createTemp('prohori_it_data_');
    final engine = await RustEngine.start(dataDir: data);
    await tester.pumpWidget(
      ProhoriApp(engine: engine, pickDirectory: () async => null),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Applications'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('start-discovery')));
    for (
      var i = 0;
      i < 100 && find.text('Detect again').evaluate().isEmpty;
      i++
    ) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    await tester.pumpAndSettle();

    // First card is on screen; the list builds later cards lazily.
    expect(find.text('Claude Code'), findsOneWidget);

    final r = (await engine.latestDiscovery())!;
    expect(r.apps.map((a) => a.displayName).toSet(), {
      'Claude Code',
      'OpenAI Codex CLI',
      'Cursor',
    });
    expect(
      r.totals.verifiedDisposable,
      300,
      reason: 'only Claude Code cache/ is documented as regenerated',
    );
    expect(r.totals.reviewRequired, 700);
    expect(
      r.totals.unknown,
      600,
      reason: 'a folder named Cache is not evidence',
    );
    expect(r.totals.protected, 100 + 5000 + 50 + 40 + 2000 + 9000);
    for (final app in r.apps) {
      for (final res in app.resources) {
        expect(
          res.cleanupEligible,
          res.classification.name == 'verifiedDisposable',
        );
      }
    }
    expect(
      _snapshot(home),
      before,
      reason: 'detection must not change anything',
    );
  }, skip: !isFakeHome);
}

/// Sizes and mtimes of the synthetic tool data only. The Flutter runtime itself
/// may create unrelated caches (e.g. `.cache`, `.dart-tool`) in the fake home.
Map<String, (int, DateTime)> _snapshot(String root) {
  const toolDirs = ['.claude', '.codex', '.config/Cursor'];
  final out = <String, (int, DateTime)>{};
  for (final d in toolDirs) {
    final dir = Directory('$root/$d');
    if (!dir.existsSync()) continue;
    for (final e in dir.listSync(recursive: true, followLinks: false)) {
      if (e is File) out[e.path] = (e.lengthSync(), e.lastModifiedSync());
    }
  }
  final f = File('$root/.claude.json');
  if (f.existsSync()) out[f.path] = (f.lengthSync(), f.lastModifiedSync());
  return out;
}
