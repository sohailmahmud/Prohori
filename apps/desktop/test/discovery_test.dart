import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:prohori/app/app.dart';
import 'package:prohori/data/engine.dart';
import 'package:prohori/features/applications/classification_bar.dart';
import 'package:prohori/features/applications/discovery_controller.dart';

import 'fake_engine.dart';

Future<FakeEngine> pumpApp(WidgetTester tester, FakeEngine e) async {
  tester.view.physicalSize = const Size(1440, 1000);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProhoriApp(engine: e, pickDirectory: () async => null),
  );
  await tester.pumpAndSettle();
  return e;
}

void main() {
  group('DiscoveryController', () {
    test('lifecycle and cancel forwarding', () async {
      final e = FakeEngine();
      final c = DiscoveryController(e);
      await c.loadLatest();
      expect(c.loaded, isTrue);
      expect(c.report, isNull);

      await c.start();
      expect(c.phase, DiscoveryPhase.running);
      e.discoveryEvents!.add(FakeEngine.dStarted(4));
      e.discoveryEvents!.add(FakeEngine.dProgress(4, 1, 3));
      await pumpEventQueue();
      expect((c.done, c.total), (1, 3));
      c.cancel();
      expect(e.discoveryCancelled, [4]);
      expect(c.phase, DiscoveryPhase.cancelling);
    });

    test('cancelled run keeps the previous complete result', () async {
      final previous = sampleDiscovery(id: 1);
      final e = FakeEngine(latest: previous);
      final c = DiscoveryController(e);
      await c.loadLatest();
      await c.start();
      e.discoveryEvents!.add(
        FakeEngine.dCompleted(2, status: ScanStatusDto.cancelled),
      );
      await pumpEventQueue();
      expect(c.report!.runId, 1);
      expect(c.warning, contains('cancelled'));
    });

    test('stream error is a failure, not silence', () async {
      final e = FakeEngine();
      final c = DiscoveryController(e);
      await c.start();
      e.discoveryEvents!.addError(Exception('unsupported operating system'));
      await pumpEventQueue();
      expect(c.phase, DiscoveryPhase.failed);
      expect(c.error, contains('unsupported'));
    });
  });

  testWidgets('applications page: empty, detect, results with evidence', (
    tester,
  ) async {
    final e = await pumpApp(tester, FakeEngine());
    await tester.tap(find.text('Applications'));
    await tester.pumpAndSettle();
    expect(find.text('Detection has not run yet'), findsOneWidget);

    await tester.tap(find.byKey(const Key('start-discovery')));
    await tester.pump();
    e.discoveryEvents!.add(FakeEngine.dStarted(1));
    e.discoveryEvents!.add(FakeEngine.dProgress(1, 0, 3));
    await tester.pump();
    await tester.pump();
    expect(find.byKey(const Key('cancel-discovery')), findsOneWidget);
    expect(find.textContaining('Measuring 1 of 3'), findsOneWidget);

    e.discoveryEvents!.add(FakeEngine.dCompleted(1));
    await tester.pumpAndSettle();
    expect(find.text('Claude Code'), findsOneWidget);
    expect(find.text('projects'), findsOneWidget);
    expect(find.text('Protected'), findsWidgets);
    expect(find.text('Needs review'), findsWidgets);
    expect(find.textContaining('versions 2.1.301'), findsOneWidget);
    expect(
      find.textContaining('protected and unknown data never'),
      findsOneWidget,
    );

    // Expanding a resource shows its source and the safety-policy override.
    await tester.tap(find.text('cache'));
    await tester.pumpAndSettle();
    expect(
      find.textContaining('Source: https://code.claude.com'),
      findsWidgets,
    );
    expect(find.textContaining('id_ed25519'), findsOneWidget);
  });

  testWidgets('no tools found is stated explicitly', (tester) async {
    final empty = DiscoveryReportDto(
      runId: 1,
      status: ScanStatusDto.completed,
      os: 'linux',
      startedAtMs: 1764400000000,
      durationMs: 5,
      apps: const [],
      totals: const ClassificationTotalsDto(
        protected: 0,
        unknown: 0,
        reviewRequired: 0,
        verifiedDisposable: 0,
        total: 0,
      ),
    );
    await pumpApp(tester, FakeEngine(latest: empty));
    await tester.tap(find.text('Applications'));
    await tester.pumpAndSettle();
    expect(find.text('No supported tools found'), findsOneWidget);
  });

  testWidgets(
    'overview shows measured classification totals from the last detection',
    (tester) async {
      await pumpApp(tester, FakeEngine(latest: sampleDiscovery()));
      expect(find.text('AI tool storage'), findsOneWidget);
      expect(find.text('3.00 MiB'), findsOneWidget); // protected
      expect(find.text('3.00 KiB'), findsOneWidget); // needs review
      expect(
        find.text('0 B'),
        findsNWidgets(2),
      ); // reclaimable + unknown, measured as zero
      expect(find.text('run detection in Applications'), findsNothing);
    },
  );

  testWidgets('classification bar segments are visible and proportional', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: SizedBox(
            width: 400,
            child: ClassificationBar(
              totals: sampleDiscovery().totals,
              showLegend: false,
            ),
          ),
        ),
      ),
    );
    final boxes = find.descendant(
      of: find.byType(ClassificationBar),
      matching: find.byType(ColoredBox),
    );
    expect(
      boxes,
      findsNWidgets(2),
    ); // protected + needs review; zero-byte classes omitted
    final sizes = [
      for (final e in boxes.evaluate()) tester.getSize(find.byWidget(e.widget)),
    ];
    for (final s in sizes) {
      expect(s.height, 8);
      expect(s.width, greaterThan(0));
    }
    expect(sizes[0].width, greaterThan(sizes[1].width * 100));
  });
}
