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
    await write('.npm/_cacache/content-v2/sha512/aa/bb', 4000);
    await write('.npm/_logs/debug.log', 10);
    await write('.gradle/caches/modules-2/a.jar', 8000);
    await write('.gradle/gradle.properties', 30);
    await write('.ollama/models/blobs/sha256-1', 12000);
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
    // Detection also inventories the real toolchain pub cache (see below),
    // which can be large on CI runners, so allow up to a minute.
    for (
      var i = 0;
      i < 600 && find.text('Detect again').evaluate().isEmpty;
      i++
    ) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(
      find.text('Detect again'),
      findsOneWidget,
      reason: 'detection did not finish within 60 s',
    );
    await tester.pumpAndSettle();

    // Cards are ordered by size and built lazily: scroll Claude Code's into view.
    await tester.scrollUntilVisible(
      find.text('Claude Code'),
      300,
      scrollable: find.byType(Scrollable).first,
    );
    expect(find.text('Claude Code'), findsOneWidget);

    final r = (await engine.latestDiscovery())!;
    // The Flutter tool needs the real PUB_CACHE, which the app inherits, so the
    // toolchain's pub cache may also be inventoried (read-only). Assertions are
    // therefore per tool, for the tools built in the fake home.
    final byName = {for (final a in r.apps) a.displayName: a};
    expect(
      byName.keys,
      containsAll([
        'Claude Code',
        'OpenAI Codex CLI',
        'Cursor',
        'npm',
        'Gradle',
        'Ollama',
      ]),
    );
    void totals(String app, {int p = 0, int u = 0, int rr = 0, int vd = 0}) {
      final t = byName[app]!.totals;
      expect(
        [t.protected, t.unknown, t.reviewRequired, t.verifiedDisposable],
        [p, u, rr, vd],
        reason: app,
      );
    }

    totals('Claude Code', p: 100 + 5000 + 50, rr: 700, vd: 300);
    totals('OpenAI Codex CLI', p: 40 + 2000);
    totals('Cursor', p: 9000, u: 600); // a folder named Cache is not evidence
    totals('npm', u: 10, vd: 4000); // only _cacache is documented as disposable
    totals('Gradle', p: 30, rr: 8000); // Gradle manages its caches itself
    totals('Ollama', p: 12000); // local models are never offered
    // Phase 5: the run is in history, and the redacted report leaks no path.
    final history = await engine.storageHistory();
    expect(history.detections, hasLength(1));
    final redacted = await engine.buildReport(redact: true);
    expect(redacted, contains('| Claude Code |'));
    expect(redacted, isNot(contains(home)));
    expect(redacted, isNot(contains('~/')));
    final full = await engine.buildReport(redact: false);
    expect(full, contains('~/.claude/'));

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
  const toolDirs = [
    '.claude',
    '.codex',
    '.config/Cursor',
    '.npm',
    '.gradle',
    '.ollama',
  ];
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
