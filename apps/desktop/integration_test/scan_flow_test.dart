// End-to-end: real Flutter UI + real Rust engine + real SQLite, against a
// synthetic fixture in a temporary directory. Never points at user data.
//
// Run: flutter test integration_test -d linux   (needs a display; use xvfb-run in CI)

import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:prohori/app/app.dart';
import 'package:prohori/data/rust_engine.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  late Directory fixture;
  late Directory dataDir;

  setUpAll(() async {
    final base = await Directory.systemTemp.createTemp('prohori_it_');
    fixture = await Directory('${base.path}/fixture').create();
    dataDir = await Directory('${base.path}/data').create();
    Future<void> write(String rel, int len) async {
      final f = File('${fixture.path}/$rel');
      await f.parent.create(recursive: true);
      await f.writeAsBytes(List.filled(len, 1));
    }

    await write('node_modules/pkg/index.js', 3000);
    await write('node_modules/pkg/big.wasm', 70000);
    await write('build/out.o', 20000);
    await write('README.md', 500);
  });

  Map<String, (int, DateTime)> snapshot() => {
    for (final e in fixture.listSync(recursive: true, followLinks: false))
      if (e is File) e.path: (e.lengthSync(), e.lastModifiedSync()),
  };

  testWidgets('scan a folder through the real engine and see exact sizes', (
    tester,
  ) async {
    final before = snapshot();
    final engine = await RustEngine.start(dataDir: dataDir);
    expect(engine.info.schemaVersion, 3);

    await tester.pumpWidget(
      ProhoriApp(engine: engine, pickDirectory: () async => fixture.path),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Explorer'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('choose-folder')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('start-scan')));

    // Wait for the report to appear (real background work, so poll).
    for (
      var i = 0;
      i < 100 && find.text('Top-level folders').evaluate().isEmpty;
      i++
    ) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    await tester.pumpAndSettle();

    expect(find.text('Completed'), findsOneWidget);
    expect(find.text('node_modules'), findsOneWidget);
    expect(find.text('build'), findsOneWidget);
    // 3000 + 70000 + 20000 + 500 = 93500 B = 91.3 KiB
    expect(find.text('91.3 KiB'), findsWidgets);
    expect(find.text('4'), findsWidgets); // files

    // History persisted to SQLite and visible on the dashboard.
    final history = await engine.listScans();
    expect(history, hasLength(1));
    expect(history.single.totals.logicalBytes, 93500);

    // Read-only guarantee: the fixture is byte-for-byte unchanged.
    expect(snapshot(), before);
  });
}
