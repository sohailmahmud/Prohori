import 'dart:async';
import 'dart:typed_data';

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
  FakeEngine({this.history = const [], this.latest});

  List<ScanSessionDto> history;
  DiscoveryReportDto? latest;
  StreamController<DiscoveryEvent>? discoveryEvents;
  final discoveryCancelled = <int>[];

  // Cleanup / quarantine scripting.
  CleanupPreviewDto? cleanupPreview;
  Object? previewError;
  StreamController<CleanupEvent>? cleanupEvents;
  final executed = <Map<String, Object>>[];
  final cleanupCancelled = <int>[];
  List<QuarantineItemDto> quarantine = const [];
  final restoreCalls = <(List<int>, RestoreConflictPolicyDto)>[];
  final purgeCalls = <(List<int>, String)>[];
  DockerUsageDto docker = const DockerUsageDto(
    available: false,
    message: 'The Docker CLI was not found on PATH.',
    rows: [],
    checkedAtMs: 1764400000000,
    sourceUrl: 'https://docs.docker.com/reference/cli/docker/system/df/',
    pruneDocUrl: 'https://docs.docker.com/reference/cli/docker/system/prune/',
  );
  int dockerCalls = 0;

  // Phase 5 scripting.
  StorageHistoryDto history5 = const StorageHistoryDto(
    detections: [],
    folders: [],
  );
  final reportCalls = <bool>[];
  ScheduleDto schedule = ScheduleDto(
    detectionIntervalHours: 0,
    scanRoots: const [],
    allowedIntervalsHours: Uint32List.fromList(const [0, 6, 24, 168]),
  );
  final scheduleCalls = <(int, List<String>)>[];
  List<UserRuleDto> rules = [];
  int _nextRule = 1;

  @override
  Future<StorageHistoryDto> storageHistory({int limit = 100}) async => history5;

  @override
  Future<String> buildReport({required bool redact}) async {
    reportCalls.add(redact);
    return redact
        ? '# Prohori storage report (redacted)'
        : '# Prohori storage report';
  }

  @override
  Future<ScheduleDto> getSchedule() async => schedule;

  @override
  Future<ScheduleDto> setSchedule({
    required int detectionIntervalHours,
    required List<String> scanRoots,
  }) async {
    scheduleCalls.add((detectionIntervalHours, scanRoots));
    schedule = ScheduleDto(
      detectionIntervalHours: detectionIntervalHours,
      scanRoots: scanRoots,
      allowedIntervalsHours: Uint32List.fromList(const [0, 6, 24, 168]),
    );
    return schedule;
  }

  @override
  Future<List<UserRuleDto>> listUserRules() async => List.of(rules);

  @override
  Future<UserRuleDto> addUserRule({
    required String path,
    required UserRuleKindDto kind,
    required String note,
  }) async {
    if (kind == UserRuleKindDto.review && path.contains('.claude')) {
      throw Exception(
        'it overlaps /home/u/.claude/cache (Claude Code), which Prohori already classifies',
      );
    }
    final r = UserRuleDto(
      id: _nextRule++,
      path: path,
      kind: kind,
      note: note,
      createdAtMs: 1764400000000,
    );
    rules.add(r);
    return r;
  }

  @override
  Future<void> deleteUserRule(int id) async =>
      rules.removeWhere((r) => r.id == id);

  @override
  Future<DockerUsageDto> dockerDiskUsage() async {
    dockerCalls++;
    return docker;
  }

  final requests = <ScanRequest>[];
  final cancelled = <int>[];
  StreamController<ScanEvent>? events;

  @override
  EngineInfo get info => const EngineInfo(
    engineVersion: '0.1.0-test',
    schemaVersion: 3,
    databasePath: '/tmp/prohori.sqlite3',
    interruptedScansRecovered: 0,
    interruptedDiscoveriesRecovered: 0,
    cleanupItemsReconciled: 0,
    quarantinePath: '/home/u/.local/share/dev.prohori.prohori/quarantine',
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

  @override
  Stream<DiscoveryEvent> startDiscovery() {
    discoveryEvents = StreamController<DiscoveryEvent>();
    return discoveryEvents!.stream;
  }

  @override
  bool cancelDiscovery(int runId) {
    discoveryCancelled.add(runId);
    return true;
  }

  @override
  Future<DiscoveryReportDto?> latestDiscovery() async => latest;

  @override
  Future<CleanupPreviewDto> prepareCleanupPreview() async {
    if (previewError != null) throw previewError!;
    return cleanupPreview ?? samplePreview();
  }

  @override
  Stream<CleanupEvent> executeCleanup({
    required int previewId,
    required List<int> itemIds,
    required List<int> acknowledgedIds,
    required bool understandsQuarantineIsNotBackup,
  }) {
    executed.add({
      'previewId': previewId,
      'items': itemIds,
      'acks': acknowledgedIds,
      'understands': understandsQuarantineIsNotBackup,
    });
    cleanupEvents = StreamController<CleanupEvent>();
    return cleanupEvents!.stream;
  }

  @override
  bool cancelCleanup(int operationId) {
    cleanupCancelled.add(operationId);
    return true;
  }

  @override
  Future<List<QuarantineItemDto>> listQuarantine() async => quarantine;

  @override
  Future<List<ItemOutcomeDto>> restoreQuarantined(
    List<int> itemIds,
    RestoreConflictPolicyDto onConflict,
  ) async {
    restoreCalls.add((itemIds, onConflict));
    return [
      for (final id in itemIds)
        ItemOutcomeDto(
          itemId: id,
          success: true,
          state: CleanupItemStateDto.restored,
          message: 'Restored to its original location.',
        ),
    ];
  }

  @override
  Future<List<ItemOutcomeDto>> purgeQuarantined(
    List<int> itemIds,
    String confirmation,
  ) async {
    purgeCalls.add((itemIds, confirmation));
    return [
      for (final id in itemIds)
        ItemOutcomeDto(
          itemId: id,
          success: true,
          state: CleanupItemStateDto.purged,
          message: 'Permanently deleted.',
        ),
    ];
  }

  static CleanupEvent cStarted(int op) => CleanupEvent(
    kind: CleanupEventKind.started,
    operationId: op,
    quarantinedCount: 0,
    quarantinedBytes: 0,
    notMovedCount: 0,
  );

  static CleanupEvent cItem(
    int op,
    int candidate,
    CleanupItemStateDto st,
    String detail,
  ) => CleanupEvent(
    kind: CleanupEventKind.itemFinished,
    operationId: op,
    candidateId: candidate,
    itemState: st,
    detail: detail,
    quarantinedCount: 0,
    quarantinedBytes: 0,
    notMovedCount: 0,
  );

  static CleanupEvent cDone(
    int op, {
    int moved = 1,
    int bytes = 300,
    int notMoved = 0,
  }) => CleanupEvent(
    kind: CleanupEventKind.completed,
    operationId: op,
    operationState: notMoved == 0
        ? CleanupOperationStateDto.completed
        : CleanupOperationStateDto.partiallyCompleted,
    quarantinedCount: moved,
    quarantinedBytes: bytes,
    notMovedCount: notMoved,
  );

  static DiscoveryEvent dStarted(int id) => DiscoveryEvent(
    kind: DiscoveryEventKind.started,
    runId: id,
    done: 0,
    total: 0,
  );

  static DiscoveryEvent dProgress(int id, int done, int total) =>
      DiscoveryEvent(
        kind: DiscoveryEventKind.progress,
        runId: id,
        done: done,
        total: total,
        currentPath: '/home/u/.claude/projects',
      );

  static DiscoveryEvent dCompleted(
    int id, {
    ScanStatusDto status = ScanStatusDto.completed,
  }) => DiscoveryEvent(
    kind: DiscoveryEventKind.completed,
    runId: id,
    done: 3,
    total: 3,
    report: sampleDiscovery(id: id, status: status),
  );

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

ClassificationTotalsDto _totals({int p = 0, int u = 0, int r = 0, int v = 0}) =>
    ClassificationTotalsDto(
      protected: p,
      unknown: u,
      reviewRequired: r,
      verifiedDisposable: v,
      total: p + u + r + v,
    );

ResourceDto _res(
  String path,
  ClassificationDto c,
  int bytes, {
  List<String> notes = const [],
  String? url = 'https://code.claude.com/docs/en/claude-directory',
}) => ResourceDto(
  path: path,
  kind: EntryKindDto.directory,
  category: ResourceCategoryDto.aiSessions,
  classification: c,
  risk: RiskLevelDto.high,
  confidence: ConfidenceDto.high,
  evidenceKind: EvidenceKindDto.officialDocumentation,
  evidenceSummary: 'Summary for ${path.split('/').last}',
  sourceUrl: url,
  policyNotes: notes,
  logicalBytes: bytes,
  allocatedBytes: null,
  fileCount: 1,
  measuredComplete: true,
  cleanupEligible: c == ClassificationDto.verifiedDisposable,
);

DiscoveryReportDto sampleDiscovery({
  int id = 1,
  ScanStatusDto status = ScanStatusDto.completed,
}) {
  final app = DiscoveredAppDto(
    detectorId: 'anthropic.claude-code',
    displayName: 'Claude Code',
    detectorVersion: '1.0.0',
    confidence: ConfidenceDto.high,
    appVersions: const ['2.1.301'],
    locations: const [
      LocationDto(
        label: 'Configuration and session data',
        path: '/home/u/.claude',
        status: LocationStatusDto.present,
      ),
    ],
    resources: [
      _res(
        '/home/u/.claude/projects',
        ClassificationDto.protected,
        3 * 1024 * 1024,
      ),
      _res('/home/u/.claude/debug', ClassificationDto.reviewRequired, 2048),
      _res(
        '/home/u/.claude/cache',
        ClassificationDto.reviewRequired,
        1024,
        notes: const [
          'Needs review: it contains "id_ed25519", a credential, key or version-control name.',
        ],
      ),
    ],
    notes: const ['On macOS, login credentials are normally in the Keychain.'],
    totals: _totals(p: 3 * 1024 * 1024, r: 3072),
  );
  return DiscoveryReportDto(
    runId: id,
    status: status,
    os: 'linux',
    startedAtMs: 1764400000000,
    durationMs: 900,
    apps: [app],
    totals: app.totals,
  );
}

CleanupCandidateDto candidate(
  int id,
  String name,
  ClassificationDto c, {
  bool ack = false,
  bool selected = false,
  List<String> blockers = const [],
  int bytes = 300,
}) => CleanupCandidateDto(
  id: id,
  appName: 'Claude Code',
  detectorId: 'anthropic.claude-code',
  path: '/home/u/.claude/$name',
  kind: EntryKindDto.directory,
  classification: c,
  category: ResourceCategoryDto.cache,
  risk: RiskLevelDto.low,
  evidenceSummary: 'Evidence for $name',
  sourceUrl: 'https://code.claude.com/docs/en/claude-directory',
  policyNotes: const [],
  logicalBytes: bytes,
  fileCount: 1,
  blockers: blockers,
  requiresAcknowledgement: ack,
  selectedByDefault: selected,
  method: "Move to Prohori's quarantine",
  recovery: 'Restorable from Quarantine until you delete it permanently.',
  consequences: const ['It is moved to quarantine.'],
);

CleanupPreviewDto samplePreview({int expiresInMs = 15 * 60 * 1000}) {
  final now = DateTime.now().millisecondsSinceEpoch;
  return CleanupPreviewDto(
    previewId: 77,
    createdAtMs: now,
    expiresAtMs: now + expiresInMs,
    candidates: [
      candidate(
        1,
        'cache',
        ClassificationDto.verifiedDisposable,
        selected: true,
      ),
      candidate(
        2,
        'debug',
        ClassificationDto.reviewRequired,
        ack: true,
        bytes: 700,
      ),
      candidate(
        3,
        'shell-snapshots',
        ClassificationDto.reviewRequired,
        ack: true,
        blockers: const [
          'Claude Code is running (claude (pid 9)). Close it and review again.',
        ],
      ),
    ],
    notOfferedProtected: 12,
    notOfferedUnknown: 1,
    notOfferedHighRiskReview: 4,
    quarantineAvailable: true,
    quarantinePath: '/home/u/.local/share/dev.prohori.prohori/quarantine',
  );
}

QuarantineItemDto quarantined(
  int id,
  String name, {
  CleanupItemStateDto state = CleanupItemStateDto.quarantined,
}) => QuarantineItemDto(
  id: id,
  operationId: 1,
  originalPath: '/home/u/.claude/$name',
  appName: 'Claude Code',
  classification: ClassificationDto.verifiedDisposable,
  kind: EntryKindDto.directory,
  logicalBytes: 300,
  fileCount: 1,
  state: state,
  detail: state == CleanupItemStateDto.recoveryRequired
      ? 'Check both locations.'
      : null,
  quarantinedAtMs: 1764400000000,
);

HistoryPointDto historyPoint(
  int id,
  int day, {
  required int p,
  int u = 0,
  int rr = 0,
  int vd = 0,
}) => HistoryPointDto(
  runId: id,
  startedAtMs: 1764400000000 + day * 86400000,
  totals: ClassificationTotalsDto(
    protected: p,
    unknown: u,
    reviewRequired: rr,
    verifiedDisposable: vd,
    total: p + u + rr + vd,
  ),
  perApp: [
    AppTotalDto(name: 'Claude Code', bytes: p + rr + vd),
    AppTotalDto(name: 'npm', bytes: u),
  ],
);
