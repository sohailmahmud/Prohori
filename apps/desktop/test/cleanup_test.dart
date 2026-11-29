import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:prohori/app/app.dart';
import 'package:prohori/data/engine.dart';
import 'package:prohori/features/cleanup/cleanup_controller.dart';
import 'package:prohori/features/quarantine/quarantine_controller.dart';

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
  group('CleanupController', () {
    test('selection rules: default, acknowledgement, blockers', () async {
      final c = CleanupController(FakeEngine());
      await c.review();
      expect(c.phase, CleanupPhase.reviewing);
      expect(c.selected, {
        1,
      }, reason: 'only unblocked verified-disposable is preselected');

      c.setSelected(2, true);
      expect(
        c.selected.contains(2),
        isFalse,
        reason: 'review item needs acknowledgement first',
      );
      c.setAcknowledged(2, true);
      c.setSelected(2, true);
      expect(c.selected, {1, 2});
      c.setAcknowledged(2, false);
      expect(c.selected, {1}, reason: 'withdrawing acknowledgement deselects');

      c.setAcknowledged(3, true);
      c.setSelected(3, true);
      expect(
        c.selected.contains(3),
        isFalse,
        reason: 'blocked items can never be selected',
      );
      expect(c.selectedBytes, 300);
    });

    test(
      'execute sends exactly the approved items and acknowledgements',
      () async {
        final e = FakeEngine();
        final c = CleanupController(e);
        var finished = 0;
        c.onOperationFinished = () => finished++;
        await c.review();
        c.setAcknowledged(2, true);
        c.setSelected(2, true);
        c.setSelected(1, false);
        await c.execute(understandsQuarantineIsNotBackup: true);
        expect(e.executed.single, {
          'previewId': 77,
          'items': [2],
          'acks': [2],
          'understands': true,
        });
        e.cleanupEvents!
          ..add(FakeEngine.cStarted(5))
          ..add(
            FakeEngine.cItem(
              5,
              2,
              CleanupItemStateDto.skipped,
              'Not moved: its contents changed since the preview.',
            ),
          )
          ..add(FakeEngine.cDone(5, moved: 0, bytes: 0, notMoved: 1));
        await pumpEventQueue();
        expect(c.phase, CleanupPhase.finished);
        expect(c.results[2]!.state, CleanupItemStateDto.skipped);
        expect(finished, 1);
      },
    );

    test('expired preview cannot be approved', () async {
      final e = FakeEngine()..cleanupPreview = samplePreview(expiresInMs: -1);
      final c = CleanupController(e);
      await c.review();
      expect(c.isExpired, isTrue);
      expect(c.canApprove, isFalse);
      await c.execute(understandsQuarantineIsNotBackup: true);
      expect(e.executed, isEmpty);
    });

    test('engine rejection is shown, not swallowed', () async {
      final e = FakeEngine();
      final c = CleanupController(e);
      await c.review();
      await c.execute(understandsQuarantineIsNotBackup: true);
      e.cleanupEvents!.addError(
        Exception('the preview expired; review cleanup again'),
      );
      await pumpEventQueue();
      expect(c.phase, CleanupPhase.failed);
      expect(c.error, contains('expired'));
    });

    test('preview failure is reported', () async {
      final c = CleanupController(
        FakeEngine()..previewError = Exception('quarantine is unavailable'),
      );
      await c.review();
      expect(c.phase, CleanupPhase.failed);
      expect(c.error, contains('quarantine'));
    });
  });

  testWidgets(
    'cleanup center: review, blocked reason, deliberate confirmation',
    (tester) async {
      final e = await pumpApp(tester, FakeEngine());
      await tester.tap(find.text('Cleanup'));
      await tester.pumpAndSettle();
      expect(find.text('Review before anything changes'), findsOneWidget);
      expect(find.byKey(const Key('approve-cleanup')), findsNothing);

      await tester.tap(find.byKey(const Key('review-cleanup')));
      await tester.pumpAndSettle();
      expect(find.text('cache'), findsOneWidget);
      expect(find.textContaining('Claude Code is running'), findsWidgets);
      expect(
        find.textContaining('Not offered: 12 protected items'),
        findsOneWidget,
      );
      expect(find.text('1 item selected · 300 B'), findsOneWidget);

      await tester.tap(find.byKey(const Key('approve-cleanup')));
      await tester.pumpAndSettle();
      final confirm = find.byKey(const Key('confirm-move'));
      expect(
        tester.widget<FilledButton>(confirm).onPressed,
        isNull,
        reason: 'needs the not-a-backup acknowledgement',
      );
      await tester.tap(find.byKey(const Key('understand-not-backup')));
      await tester.pump();
      await tester.tap(confirm);
      // Executing shows an indeterminate progress bar, so pump frames instead of settling.
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));
      expect(e.executed.single['items'], [1]);
      expect(e.executed.single['understands'], isTrue);

      e.cleanupEvents!
        ..add(FakeEngine.cStarted(3))
        ..add(
          FakeEngine.cItem(
            3,
            1,
            CleanupItemStateDto.quarantined,
            'Moved to quarantine.',
          ),
        )
        ..add(FakeEngine.cDone(3));
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('cleanup-summary')), findsOneWidget);
      expect(
        find.textContaining('1 item (300 B) moved to quarantine'),
        findsOneWidget,
      );
    },
  );

  testWidgets('cancelling the confirmation moves nothing', (tester) async {
    final e = await pumpApp(tester, FakeEngine());
    await tester.tap(find.text('Cleanup'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('review-cleanup')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('approve-cleanup')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(e.executed, isEmpty);
  });

  group('Quarantine', () {
    test('controller restore and purge pass through choices', () async {
      final e = FakeEngine()..quarantine = [quarantined(10, 'cache')];
      final q = QuarantineController(e);
      await q.refresh();
      expect(q.totalBytes, 300);
      q.setSelected(10, true);
      await q.restore(RestoreConflictPolicyDto.restoreAlongside);
      expect(e.restoreCalls.single.$1, [10]);
      expect(
        e.restoreCalls.single.$2,
        RestoreConflictPolicyDto.restoreAlongside,
      );
      expect(q.selected, isEmpty);
      q.setSelected(10, true);
      await q.purge('DELETE');
      expect(e.purgeCalls.single.$1, [10]);
      expect(e.purgeCalls.single.$2, 'DELETE');
    });

    testWidgets('page: restore dialog and typed DELETE gate', (tester) async {
      final e = FakeEngine()
        ..quarantine = [
          quarantined(10, 'cache'),
          quarantined(11, 'debug', state: CleanupItemStateDto.recoveryRequired),
        ];
      await pumpApp(tester, e);
      await tester.tap(find.text('Quarantine'));
      await tester.pumpAndSettle();
      expect(find.textContaining('Quarantine is not a backup'), findsOneWidget);
      expect(find.text('Needs attention'), findsOneWidget);

      await tester.tap(find.byKey(const Key('q-10')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('restore-selected')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('confirm-restore')));
      await tester.pumpAndSettle();
      expect(
        e.restoreCalls.single.$2,
        RestoreConflictPolicyDto.skip,
        reason: 'safe default',
      );

      await tester.tap(find.byKey(const Key('q-10')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('purge-selected')));
      await tester.pumpAndSettle();
      final purge = find.byKey(const Key('confirm-purge'));
      expect(tester.widget<FilledButton>(purge).onPressed, isNull);
      await tester.enterText(
        find.byKey(const Key('purge-confirmation')),
        'delete',
      );
      await tester.pump();
      expect(
        tester.widget<FilledButton>(purge).onPressed,
        isNull,
        reason: 'case-sensitive',
      );
      await tester.enterText(
        find.byKey(const Key('purge-confirmation')),
        'DELETE',
      );
      await tester.pump();
      await tester.tap(purge);
      await tester.pumpAndSettle();
      expect(e.purgeCalls.single.$1, [10]);
      expect(e.purgeCalls.single.$2, 'DELETE');
    });

    testWidgets('empty quarantine is explained', (tester) async {
      await pumpApp(tester, FakeEngine());
      await tester.tap(find.text('Quarantine'));
      await tester.pumpAndSettle();
      expect(find.text('Quarantine is empty'), findsOneWidget);
    });
  });
}
