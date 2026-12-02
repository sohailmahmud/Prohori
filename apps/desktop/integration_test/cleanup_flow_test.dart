// End-to-end cleanup: real UI + bridge + planner + quarantine + SQLite.
//
// SAFETY: refuses to run unless HOME is a disposable `prohori-fake-home.*`
// temp directory; every file it moves is synthetic.
//
// If a real Claude Code process is visible (e.g. a developer running it), the
// engine must block Claude Code items: the test then verifies the blocked path.
// scripts/check.sh runs it in a fresh PID namespace so the full move/restore
// path is exercised.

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
    await f.writeAsBytes(List.filled(len, 3));
  }

  Future<void> settleUntil(WidgetTester t, Finder f) async {
    for (var i = 0; i < 100 && f.evaluate().isEmpty; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
  }

  testWidgets('review, approve, quarantine and restore synthetic data', (
    t,
  ) async {
    await write('.claude/cache/changelog.md', 300);
    await write('.claude/debug/session.txt', 700);
    await write('.claude/projects/p/s.jsonl', 5000);
    await write('.claude/settings.json', 20);

    final data = await Directory.systemTemp.createTemp('prohori_it_data_');
    final engine = await RustEngine.start(dataDir: data);
    await t.pumpWidget(
      ProhoriApp(engine: engine, pickDirectory: () async => null),
    );
    await t.pumpAndSettle();
    await t.tap(find.text('Cleanup'));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('review-cleanup')));
    await settleUntil(t, find.text('cache'));
    await t.pumpAndSettle();
    expect(find.text('cache'), findsOneWidget);
    expect(find.text('debug'), findsOneWidget);
    expect(
      find.text('projects'),
      findsNothing,
      reason: 'protected data is never offered',
    );

    if (find.textContaining('Claude Code is running').evaluate().isNotEmpty) {
      // Blocked path: nothing selectable, nothing moved.
      debugPrint(
        'cleanup e2e: Claude Code is running here; verified the BLOCKED path',
      );
      expect(find.text('0 items selected · 0 B'), findsOneWidget);
      expect(Directory('$home/.claude/cache').existsSync(), isTrue);
      return;
    }

    debugPrint('cleanup e2e: verifying the FULL quarantine/restore path');
    // Full path. Candidate ids follow detector order: 1 = cache, 2 = debug.
    expect(find.text('1 item selected · 300 B'), findsOneWidget);
    await t.tap(find.byKey(const Key('ack-2')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('select-2')));
    await t.pumpAndSettle();
    expect(find.text('2 items selected · 1000 B'), findsOneWidget);

    await t.tap(find.byKey(const Key('approve-cleanup')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('understand-not-backup')));
    await t.pump();
    await t.tap(find.byKey(const Key('confirm-move')));
    await settleUntil(t, find.byKey(const Key('cleanup-summary')));
    await t.pumpAndSettle();
    expect(
      find.textContaining('2 items (1000 B) moved to quarantine'),
      findsOneWidget,
    );

    expect(Directory('$home/.claude/cache').existsSync(), isFalse);
    expect(Directory('$home/.claude/debug').existsSync(), isFalse);
    expect(File('$home/.claude/projects/p/s.jsonl').lengthSync(), 5000);
    final q = await engine.listQuarantine();
    expect(q, hasLength(2));

    // Restore both through the Quarantine page.
    await t.tap(find.text('Quarantine'));
    await t.pumpAndSettle();
    for (final item in q) {
      await t.tap(find.byKey(Key('q-${item.id}')));
      await t.pumpAndSettle();
    }
    await t.tap(find.byKey(const Key('restore-selected')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('confirm-restore')));
    await settleUntil(t, find.text('Quarantine is empty'));
    await t.pumpAndSettle();
    expect(find.text('Quarantine is empty'), findsOneWidget);
    expect(File('$home/.claude/cache/changelog.md').lengthSync(), 300);
    expect(File('$home/.claude/debug/session.txt').lengthSync(), 700);
  }, skip: !isFakeHome);
}
