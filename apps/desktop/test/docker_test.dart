import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:prohori/data/engine.dart';
import 'package:prohori/features/applications/docker_card.dart';

import 'fake_engine.dart';

Future<void> pumpCard(WidgetTester t, FakeEngine e) async {
  t.view.physicalSize = const Size(1200, 900);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
  await t.pumpWidget(
    MaterialApp(
      home: Scaffold(
        body: SingleChildScrollView(child: DockerCard(engine: e)),
      ),
    ),
  );
}

void main() {
  testWidgets('Docker is only queried on request, and absence is explained', (
    t,
  ) async {
    final e = FakeEngine();
    await pumpCard(t, e);
    expect(
      e.dockerCalls,
      0,
      reason: 'never runs Docker without the user asking',
    );
    await t.tap(find.byKey(const Key('check-docker')));
    await t.pumpAndSettle();
    expect(e.dockerCalls, 1);
    expect(find.text('The Docker CLI was not found on PATH.'), findsOneWidget);
    expect(find.byKey(const Key('docker-table')), findsNothing);
  });

  testWidgets('reported figures are shown verbatim with the source', (t) async {
    final e = FakeEngine()
      ..docker = const DockerUsageDto(
        available: true,
        rows: [
          DockerUsageRowDto(
            kind: 'Images',
            total: '5',
            active: '2',
            size: '16.43MB',
            reclaimable: '11.63MB (70%)',
          ),
          DockerUsageRowDto(
            kind: 'Build Cache',
            total: '14',
            active: '0',
            size: '1.2GB',
            reclaimable: '1.2GB',
          ),
        ],
        dockerPath: '/usr/bin/docker',
        checkedAtMs: 1764400000000,
        sourceUrl: 'https://docs.docker.com/reference/cli/docker/system/df/',
        pruneDocUrl:
            'https://docs.docker.com/reference/cli/docker/system/prune/',
      );
    await pumpCard(t, e);
    await t.tap(find.byKey(const Key('check-docker')));
    await t.pumpAndSettle();
    expect(find.text('11.63MB (70%)'), findsOneWidget);
    expect(find.text('Build Cache'), findsOneWidget);
    expect(find.textContaining('docker system prune'), findsOneWidget);
    expect(
      find.textContaining('Source: https://docs.docker.com'),
      findsOneWidget,
    );
  });
}
