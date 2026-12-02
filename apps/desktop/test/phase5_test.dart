import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:prohori/app/app.dart';
import 'package:prohori/data/engine.dart';

import 'fake_engine.dart';

const mib = 1024 * 1024;

Future<FakeEngine> pumpApp(WidgetTester t, FakeEngine e, {String? pick}) async {
  t.view.physicalSize = const Size(1440, 1100);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
  await t.pumpWidget(ProhoriApp(engine: e, pickDirectory: () async => pick));
  await t.pumpAndSettle();
  return e;
}

FakeEngine withHistory() => FakeEngine(latest: sampleDiscovery())
  ..history5 = StorageHistoryDto(
    detections: [
      historyPoint(1, 0, p: 100 * mib, u: 10 * mib, rr: 20 * mib),
      historyPoint(2, 7, p: 120 * mib, u: 10 * mib, rr: 40 * mib, vd: 5 * mib),
      historyPoint(3, 14, p: 150 * mib, u: 12 * mib, rr: 60 * mib, vd: 6 * mib),
    ],
    folders: [
      RootSeriesDto(
        root: '/work/app',
        points: [
          RootPointDto(
            sessionId: 1,
            startedAtMs: 1764400000000,
            logicalBytes: 300 * mib,
            files: 10,
          ),
          RootPointDto(
            sessionId: 2,
            startedAtMs: 1765000000000,
            logicalBytes: 200 * mib,
            files: 8,
          ),
        ],
      ),
    ],
  );

void main() {
  testWidgets('insights: no chart without history, explained', (t) async {
    await pumpApp(t, FakeEngine());
    await t.tap(find.text('Insights'));
    await t.pumpAndSettle();
    expect(find.text('Not enough history yet'), findsOneWidget);
    expect(find.byKey(const Key('toggle-table')), findsNothing);
  });

  testWidgets('insights: chart, table view, per-tool and folder changes', (
    t,
  ) async {
    await pumpApp(t, withHistory());
    await t.tap(find.text('Insights'));
    await t.pumpAndSettle();
    // Each stacked segment renders with real height, and a zero class is omitted.
    final seg = find.byKey(const ValueKey('seg-3-protected'));
    expect(seg, findsOneWidget);
    expect(t.getSize(seg).height, greaterThan(10));
    expect(
      find.byKey(const ValueKey('seg-1-verifiedDisposable')),
      findsNothing,
    );
    // The tallest bar touches the top: the latest run is the maximum.
    expect(find.text('228 MiB'), findsWidgets);

    await t.tap(find.byKey(const Key('toggle-table')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('history-table')), findsOneWidget);
    expect(find.text('150 MiB'), findsWidgets);

    expect(find.byKey(const Key('by-tool-table')), findsOneWidget);
    expect(
      find.text('+96.0 MiB'),
      findsOneWidget,
      reason: 'Claude Code 120 → 216 MiB',
    );
    expect(
      find.text('−100 MiB'),
      findsOneWidget,
      reason: 'folder shrank 300 → 200 MiB',
    );
  });

  testWidgets('overview shows a measured trend once there are two detections', (
    t,
  ) async {
    await pumpApp(t, withHistory());
    expect(find.textContaining('+98.0 MiB since'), findsOneWidget);
    expect(find.textContaining('(3 detections)'), findsOneWidget);
  });

  testWidgets('reports go to the clipboard, redacted on request', (t) async {
    final e = await pumpApp(t, withHistory());
    String? copied;
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method == 'Clipboard.setData') {
          copied = (call.arguments as Map)['text'] as String;
        }
        return null;
      },
    );
    addTearDown(
      () => t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        null,
      ),
    );
    await t.tap(find.text('Insights'));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('copy-redacted')));
    await t.pumpAndSettle();
    expect(e.reportCalls, [true]);
    expect(copied, contains('(redacted)'));
    expect(find.textContaining('no paths or folder names'), findsOneWidget);
  });

  testWidgets('automation: schedule, folders and rules', (t) async {
    final e = await pumpApp(t, FakeEngine(), pick: '/home/u/old-builds');
    await t.tap(find.text('Automation'));
    await t.pumpAndSettle();
    expect(find.text('Off.'), findsOneWidget);

    await t.tap(find.text('Daily'));
    await t.pumpAndSettle();
    expect(e.scheduleCalls.last.$1, 24);
    expect(find.textContaining('Next: within a minute'), findsOneWidget);

    await t.tap(find.byKey(const Key('add-scan-root')));
    await t.pumpAndSettle();
    expect(e.scheduleCalls.last.$2, ['/home/u/old-builds']);

    await t.tap(find.byKey(const Key('add-review-rule')));
    await t.pumpAndSettle();
    expect(find.text('Add this folder for review?'), findsOneWidget);
    expect(
      find.textContaining('you must review and acknowledge it'),
      findsOneWidget,
    );
    await t.enterText(find.byKey(const Key('rule-note')), 'old CI output');
    await t.tap(find.byKey(const Key('confirm-rule')));
    await t.pumpAndSettle();
    expect(e.rules.single.kind, UserRuleKindDto.review);
    expect(find.textContaining('old CI output'), findsOneWidget);

    await t.tap(find.byTooltip('Delete rule'));
    await t.pumpAndSettle();
    expect(e.rules, isEmpty);
  });

  testWidgets('automation: a refused review rule shows the engine\'s reason', (
    t,
  ) async {
    final e = await pumpApp(t, FakeEngine(), pick: '/home/u/.claude');
    await t.tap(find.text('Automation'));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('add-review-rule')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('confirm-rule')));
    await t.pumpAndSettle();
    expect(e.rules, isEmpty);
    expect(find.byKey(const Key('automation-error')), findsOneWidget);
    expect(find.textContaining('already classifies'), findsOneWidget);

    await t.tap(find.byKey(const Key('add-protect-rule')));
    await t.pumpAndSettle();
    expect(
      find.textContaining('Nothing at, inside, or containing this folder'),
      findsOneWidget,
    );
    await t.tap(find.byKey(const Key('confirm-rule')));
    await t.pumpAndSettle();
    expect(e.rules.single.kind, UserRuleKindDto.protect);
    expect(
      find.byKey(const Key('automation-error')),
      findsNothing,
      reason: 'error clears on success',
    );
  });
}
