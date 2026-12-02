import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:prohori/app/app.dart';
import 'package:prohori/app/licenses.dart';

import 'fake_engine.dart';

void main() {
  test('every generated Rust notice parses with crate names and text', () {
    final text = File('assets/licenses/rust_crates.txt').readAsStringSync();
    final entries = parseRustNotices(text);
    final blocks = RegExp(r'^Crates: ', multiLine: true).allMatches(text);
    expect(entries, hasLength(blocks.length));
    final crates = entries.expand((e) => e.packages).toSet();
    expect(crates, containsAll(['rusqlite', 'flutter_rust_bridge', 'rustix']));
    for (final e in entries) {
      expect(e.packages, isNotEmpty);
      expect(
        e.paragraphs.map((p) => p.text).join(),
        isNotEmpty,
        reason: '${e.packages.first} has license text',
      );
    }
  });

  test('notices with Windows (CRLF) line endings parse the same', () {
    final text = File('assets/licenses/rust_crates.txt').readAsStringSync();
    final lf = parseRustNotices(text.replaceAll('\r\n', '\n'));
    final crlf = parseRustNotices(
      text.replaceAll('\r\n', '\n').replaceAll('\n', '\r\n'),
    );
    expect(crlf.length, lf.length);
    expect(lf, isNotEmpty);
  });

  testWidgets('Settings opens the open-source licenses page', (t) async {
    t.view.physicalSize = const Size(1440, 1100);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    await t.pumpWidget(ProhoriApp(engine: FakeEngine()));
    await t.pumpAndSettle();
    await t.tap(find.text('Settings'));
    await t.pumpAndSettle();
    expect(find.textContaining('Apache License 2.0'), findsOneWidget);
    await t.tap(find.byKey(const Key('open-source-licenses')));
    await t.pumpAndSettle();
    expect(find.byType(LicensePage), findsOneWidget);
  });
}
