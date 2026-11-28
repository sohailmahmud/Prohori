import 'dart:async';

import 'package:prohori/data/engine.dart';

const _zeroTotals = ScanTotalsDto(
  files: 0,
  directories: 0,
  symlinks: 0,
  otherEntries: 0,
  logicalBytes: 0,
  allocatedBytes: null,
  hardlinkDuplicates: 0,
  issues: 0,
);

ScanReportDto sampleReport({
  int id = 1,
  ScanStatusDto status = ScanStatusDto.completed,
}) => ScanReportDto(
  sessionId: id,
  root: '/work',
  status: status,
  startedAtMs: 1764360000000,
  durationMs: 1500,
  totals: const ScanTotalsDto(
    files: 3,
    directories: 2,
    symlinks: 1,
    otherEntries: 0,
    logicalBytes: 3 * 1024 * 1024,
    allocatedBytes: 3 * 1024 * 1024,
    hardlinkDuplicates: 0,
    issues: 1,
  ),
  rootChildren: const [
    EntrySummaryDto(
      path: '/work/node_modules',
      kind: EntryKindDto.directory,
      logicalBytes: 2 * 1024 * 1024,
      allocatedBytes: null,
      fileCount: 2,
      complete: true,
    ),
    EntrySummaryDto(
      path: '/work/locked',
      kind: EntryKindDto.directory,
      logicalBytes: 0,
      allocatedBytes: null,
      fileCount: 0,
      complete: false,
    ),
  ],
  topFiles: const [
    EntrySummaryDto(
      path: '/work/node_modules/big.bin',
      kind: EntryKindDto.file,
      logicalBytes: 2 * 1024 * 1024,
      allocatedBytes: null,
      fileCount: 1,
      complete: true,
    ),
  ],
  topDirs: const [],
  issues: const [
    ScanIssueDto(
      kind: IssueKindDto.permissionDenied,
      path: '/work/locked',
      message: 'denied',
    ),
  ],
);

/// Scriptable engine. Tests push events through [events].
class FakeEngine implements ProhoriEngine {
  FakeEngine({this.history = const []});

  List<ScanSessionDto> history;
  final requests = <ScanRequest>[];
  final cancelled = <int>[];
  StreamController<ScanEvent>? events;

  @override
  EngineInfo get info => const EngineInfo(
    engineVersion: '0.1.0-test',
    schemaVersion: 1,
    databasePath: '/tmp/prohori.sqlite3',
    interruptedScansRecovered: 0,
    allocatedSizeSupported: true,
  );

  @override
  int get defaultConcurrency => 2;

  @override
  Stream<ScanEvent> startScan(ScanRequest request) {
    requests.add(request);
    events = StreamController<ScanEvent>();
    return events!.stream;
  }

  @override
  bool cancelScan(int sessionId) {
    cancelled.add(sessionId);
    return true;
  }

  @override
  Future<List<ScanSessionDto>> listScans({int limit = 20}) async => history;

  @override
  Future<ScanReportDto> loadScan(int sessionId) async =>
      sampleReport(id: sessionId);

  static ScanEvent started(int id) =>
      ScanEvent(kind: ScanEventKind.started, sessionId: id);

  static ScanEvent progress(int id, {int files = 10, int bytes = 4096}) =>
      ScanEvent(
        kind: ScanEventKind.progress,
        sessionId: id,
        progress: ScanProgressDto(
          files: files,
          directories: 2,
          logicalBytes: bytes,
          issues: 0,
          currentPath: '/work/src',
          elapsedMs: 250,
        ),
      );

  static ScanEvent completed(
    int id, {
    ScanStatusDto status = ScanStatusDto.completed,
  }) => ScanEvent(
    kind: ScanEventKind.completed,
    sessionId: id,
    report: sampleReport(id: id, status: status),
  );

  static ScanSessionDto session(
    int id, {
    ScanStatusDto status = ScanStatusDto.completed,
  }) => ScanSessionDto(
    id: id,
    rootPath: '/work',
    status: status,
    startedAtMs: 1764360000000,
    finishedAtMs: 1764360001500,
    durationMs: 1500,
    totals: _zeroTotals,
    errorMessage: null,
  );
}
