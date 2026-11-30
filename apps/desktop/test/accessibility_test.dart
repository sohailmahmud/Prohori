// Accessibility review: every page, populated with data, in both themes,
// against Flutter's built-in guidelines; plus keyboard-only navigation.

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:prohori/app/app.dart';
import 'package:prohori/data/engine.dart';

import 'fake_engine.dart';

const pages = [
  'Overview',
  'Applications',
  'Explorer',
  'Cleanup',
  'Quarantine',
  'Insights',
  'Automation',
  'Settings',
];

FakeEngine populated() {
  const mib = 1024 * 1024;
  return FakeEngine(history: [FakeEngine.session(1)], latest: sampleDiscovery())
    ..quarantine = [quarantined(10, 'cache')]
    ..rules = [
      const UserRuleDto(
        id: 1,
        path: '/home/u/old',
        kind: UserRuleKindDto.review,
        note: 'old builds',
        createdAtMs: 1764400000000,
      ),
    ]
    ..history5 = StorageHistoryDto(
      detections: [
        historyPoint(1, 0, p: 100 * mib, u: 10 * mib, rr: 20 * mib),
        historyPoint(
          2,
          7,
          p: 120 * mib,
          u: 10 * mib,
          rr: 40 * mib,
          vd: 5 * mib,
        ),
      ],
      folders: const [],
    );
}

Future<void> pumpApp(WidgetTester t, FakeEngine e, ThemeMode mode) async {
  t.view.physicalSize = const Size(1440, 1000);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
  await t.pumpWidget(
    ProhoriApp(
      engine: e,
      pickDirectory: () async => null,
      initialThemeMode: mode,
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  for (final mode in [ThemeMode.dark, ThemeMode.light]) {
    for (final page in pages) {
      testWidgets('$page meets guidelines (${mode.name})', (t) async {
        final handle = t.ensureSemantics();
        await pumpApp(t, populated(), mode);
        await t.tap(find.text(page).first);
        await t.pumpAndSettle();
        if (page == 'Cleanup') {
          await t.tap(find.byKey(const Key('review-cleanup')));
          await t.pumpAndSettle();
        }
        await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
        await expectLater(t, meetsGuideline(textContrastGuideline));
        handle.dispose();
      });
    }
  }

  testWidgets(
    'keyboard only: reach a page and the primary action with Tab and Enter',
    (t) async {
      final e = populated();
      await pumpApp(t, e, ThemeMode.dark);
      // Move focus through the navigation rail until "Cleanup" is focused, then activate it.
      var reached = false;
      for (var i = 0; i < 40 && !reached; i++) {
        await t.sendKeyEvent(LogicalKeyboardKey.tab);
        await t.pump();
        final focused = FocusManager.instance.primaryFocus?.context?.widget;
        reached =
            focused != null &&
            find
                .descendant(
                  of: find.byWidget(focused),
                  matching: find.text('Cleanup'),
                )
                .evaluate()
                .isNotEmpty;
      }
      expect(reached, isTrue, reason: 'Cleanup destination reachable with Tab');
      await t.sendKeyEvent(LogicalKeyboardKey.enter);
      await t.pumpAndSettle();
      expect(find.byKey(const Key('review-cleanup')), findsOneWidget);

      // Tab to "Review cleanup" and activate it from the keyboard.
      var onButton = false;
      for (var i = 0; i < 40 && !onButton; i++) {
        await t.sendKeyEvent(LogicalKeyboardKey.tab);
        await t.pump();
        onButton =
            FocusManager.instance.primaryFocus?.context
                    ?.findAncestorWidgetOfExactType<FilledButton>()
                    ?.key ==
                const Key('review-cleanup') ||
            FocusManager.instance.primaryFocus?.context?.widget.key ==
                const Key('review-cleanup');
      }
      expect(onButton, isTrue, reason: 'Review cleanup reachable with Tab');
      await t.sendKeyEvent(LogicalKeyboardKey.enter);
      await t.pumpAndSettle();
      expect(
        find.text('cache'),
        findsWidgets,
        reason: 'preview opened from the keyboard',
      );
    },
  );
}
