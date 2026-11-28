import 'package:flutter_test/flutter_test.dart';
import 'package:prohori/data/engine.dart';
import 'package:prohori/features/explorer/scan_controller.dart';

import 'fake_engine.dart';

void main() {
  late FakeEngine engine;
  late ScanController c;

  setUp(() {
    engine = FakeEngine();
    c = ScanController(engine);
  });

  test('cannot start without a selected folder', () async {
    await c.start();
    expect(engine.requests, isEmpty);
    expect(c.phase, ScanPhase.idle);
  });

  test('full lifecycle: started, progress, completed', () async {
    c.selectPath('/work');
    await c.start();
    expect(c.phase, ScanPhase.starting);
    expect(engine.requests.single.rootPath, '/work');
    expect(engine.requests.single.stayOnFilesystem, isTrue);

    engine.events!.add(FakeEngine.started(7));
    await pumpEventQueue();
    expect(c.phase, ScanPhase.running);

    engine.events!.add(FakeEngine.progress(7, files: 42));
    await pumpEventQueue();
    expect(c.progress!.files, 42);

    engine.events!.add(FakeEngine.completed(7));
    await pumpEventQueue();
    expect(c.phase, ScanPhase.finished);
    expect(c.report!.sessionId, 7);
    expect(c.isBusy, isFalse);
  });

  test('cancel forwards the session id', () async {
    c.selectPath('/work');
    await c.start();
    engine.events!.add(FakeEngine.started(3));
    await pumpEventQueue();
    c.cancel();
    expect(c.phase, ScanPhase.cancelling);
    expect(engine.cancelled, [3]);
    engine.events!.add(
      FakeEngine.completed(3, status: ScanStatusDto.cancelled),
    );
    await pumpEventQueue();
    expect(c.report!.status, ScanStatusDto.cancelled);
  });

  test(
    'cancel pressed before the session id arrives is applied on start',
    () async {
      c.selectPath('/work');
      await c.start();
      c.cancel();
      expect(engine.cancelled, isEmpty);
      engine.events!.add(FakeEngine.started(9));
      await pumpEventQueue();
      expect(engine.cancelled, [9]);
      expect(c.phase, ScanPhase.cancelling);
    },
  );

  test('stream error (invalid root) becomes a failed state', () async {
    c.selectPath('/missing');
    await c.start();
    engine.events!.addError(Exception('scan root does not exist: /missing'));
    await pumpEventQueue();
    expect(c.phase, ScanPhase.failed);
    expect(c.error, contains('does not exist'));
  });

  test('stream closing without a result is reported, not ignored', () async {
    c.selectPath('/work');
    await c.start();
    await engine.events!.close();
    await pumpEventQueue();
    expect(c.phase, ScanPhase.failed);
  });

  test('settings cannot change while busy', () async {
    c.selectPath('/work');
    await c.start();
    c.setStayOnFilesystem(false);
    c.selectPath('/other');
    expect(c.stayOnFilesystem, isTrue);
    expect(c.selectedPath, '/work');
  });

  test('history loads', () async {
    engine.history = [FakeEngine.session(1), FakeEngine.session(2)];
    await c.refreshHistory();
    expect(c.historyLoaded, isTrue);
    expect(c.history.length, 2);
  });
}
