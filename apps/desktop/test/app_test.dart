import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:prohori/app/app.dart';
import 'package:prohori/data/engine.dart';

import 'fake_engine.dart';

Future<FakeEngine> pumpApp(
  WidgetTester tester, {
  FakeEngine? engine,
  String? pick = '/work',
}) async {
  final e = engine ?? FakeEngine();
  tester.view.physicalSize = const Size(1440, 900);
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProhoriApp(engine: e, pickDirectory: () async => pick),
  );
  await tester.pumpAndSettle();
  return e;
}

void main() {
  testWidgets(
    'overview shows unavailable classification honestly, with empty history',
    (tester) async {
      await pumpApp(tester);
      expect(find.text('Overview'), findsWidgets);
      expect(find.text('No scans yet'), findsOneWidget);
      expect(find.text('run detection in Applications'), findsNWidgets(4));
      // No fabricated numbers: storage values render as unavailable.
      expect(find.text('run a scan to measure'), findsNWidgets(2));
    },
  );

  testWidgets('navigation reaches every section', (tester) async {
    await pumpApp(tester);
    await tester.tap(find.text('Insights'));
    await tester.pumpAndSettle();
    expect(find.text('Not enough history yet'), findsOneWidget);
    await tester.tap(find.text('Automation'));
    await tester.pumpAndSettle();
    expect(find.text('Scheduled scans'), findsOneWidget);
    expect(
      find.textContaining('Nothing is ever cleaned automatically'),
      findsOneWidget,
    );
    await tester.tap(find.text('Settings'));
    await tester.pumpAndSettle();
    expect(find.text('Diagnostics'), findsOneWidget);
    expect(find.textContaining('no account, telemetry'), findsOneWidget);
  });

  testWidgets('scan flow: choose folder, start, progress, cancel, report', (
    tester,
  ) async {
    final engine = await pumpApp(tester);
    await tester.tap(find.text('Explorer'));
    await tester.pumpAndSettle();

    final start = find.byKey(const Key('start-scan'));
    expect(
      tester.widget<FilledButton>(start).onPressed,
      isNull,
      reason: 'disabled until a folder is chosen',
    );

    await tester.tap(find.byKey(const Key('choose-folder')));
    await tester.pumpAndSettle();
    expect(find.text('/work'), findsOneWidget);

    await tester.tap(start);
    await tester.pump();
    engine.events!.add(FakeEngine.started(5));
    engine.events!.add(FakeEngine.progress(5, files: 1234, bytes: 2048));
    await tester.pump();
    await tester.pump();
    expect(find.text('Scanning…'), findsOneWidget);
    expect(find.text('1,234'), findsOneWidget);
    expect(find.text('2.00 KiB'), findsOneWidget);

    await tester.tap(find.byKey(const Key('cancel-scan')));
    await tester.pump();
    expect(engine.cancelled, [5]);
    expect(find.text('Cancelling…'), findsOneWidget);

    engine.events!.add(FakeEngine.completed(5));
    await tester.pumpAndSettle();
    expect(find.text('Top-level folders'), findsOneWidget);
    expect(find.text('node_modules'), findsOneWidget);
    expect(
      find.text('partial'),
      findsOneWidget,
      reason: 'incomplete folder is labelled',
    );
    // Logical and allocated sizes are both 3 MiB in the sample.
    expect(find.text('3.00 MiB'), findsNWidgets(2));
  });

  testWidgets('cancelled report is labelled partial', (tester) async {
    final engine = await pumpApp(tester);
    await tester.tap(find.text('Explorer'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('choose-folder')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('start-scan')));
    await tester.pump();
    engine.events!.add(FakeEngine.started(1));
    engine.events!.add(
      FakeEngine.completed(1, status: ScanStatusDto.cancelled),
    );
    await tester.pumpAndSettle();
    expect(find.text('Cancelled (partial)'), findsOneWidget);
    expect(find.textContaining('did not finish'), findsOneWidget);
  });

  testWidgets('failed scan shows the engine error', (tester) async {
    final engine = await pumpApp(tester);
    await tester.tap(find.text('Explorer'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('choose-folder')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('start-scan')));
    await tester.pump();
    engine.events!.addError(
      Exception('permission denied reading scan root: /work'),
    );
    await tester.pumpAndSettle();
    expect(find.text('Scan could not complete'), findsOneWidget);
    expect(find.textContaining('permission denied'), findsOneWidget);
  });

  testWidgets('history entry opens its report', (tester) async {
    await pumpApp(tester, engine: FakeEngine(history: [FakeEngine.session(4)]));
    await tester.tap(find.text('/work').first);
    await tester.pumpAndSettle();
    expect(find.text('Storage Explorer'), findsOneWidget);
    expect(find.text('node_modules'), findsOneWidget);
  });

  testWidgets('issues tab lists permission problems', (tester) async {
    await pumpApp(tester, engine: FakeEngine(history: [FakeEngine.session(4)]));
    await tester.tap(find.text('/work').first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Issues (1)'));
    await tester.pumpAndSettle();
    expect(find.text('Permission denied'), findsOneWidget);
  });

  testWidgets('meets basic accessibility guidelines', (tester) async {
    final handle = tester.ensureSemantics();
    await pumpApp(tester);
    await expectLater(tester, meetsGuideline(labeledTapTargetGuideline));
    await expectLater(tester, meetsGuideline(textContrastGuideline));
    handle.dispose();
  });
}
