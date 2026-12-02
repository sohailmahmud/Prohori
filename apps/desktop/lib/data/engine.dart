import '../src/rust/api/automation.dart';
import '../src/rust/api/cleanup.dart';
import '../src/rust/api/discovery.dart';
import '../src/rust/api/docker.dart';
import '../src/rust/api/insights.dart';
import '../src/rust/api/rules.dart';
import '../src/rust/api/scan.dart';

export '../src/rust/api/automation.dart' show ScheduleDto;
export '../src/rust/api/insights.dart'
    show
        AppTotalDto,
        HistoryPointDto,
        RootPointDto,
        RootSeriesDto,
        StorageHistoryDto;
export '../src/rust/api/rules.dart' show UserRuleDto, UserRuleKindDto;
export '../src/rust/api/cleanup.dart'
    show
        CleanupCandidateDto,
        CleanupEvent,
        CleanupEventKind,
        CleanupItemStateDto,
        CleanupOperationStateDto,
        CleanupPreviewDto,
        ItemOutcomeDto,
        QuarantineItemDto,
        RestoreConflictPolicyDto;
export '../src/rust/api/docker.dart' show DockerUsageDto, DockerUsageRowDto;
export '../src/rust/api/discovery.dart'
    show
        ClassificationDto,
        ClassificationTotalsDto,
        ConfidenceDto,
        DiscoveredAppDto,
        DiscoveryEvent,
        DiscoveryEventKind,
        DiscoveryReportDto,
        EvidenceKindDto,
        LocationDto,
        LocationStatusDto,
        ResourceCategoryDto,
        ResourceDto,
        RiskLevelDto;

export '../src/rust/api/scan.dart'
    show
        EngineInfo,
        EntryKindDto,
        EntrySummaryDto,
        IssueKindDto,
        ScanEvent,
        ScanEventKind,
        ScanIssueDto,
        ScanProgressDto,
        ScanReportDto,
        ScanRequest,
        ScanSessionDto,
        ScanStatusDto,
        ScanTotalsDto;

/// The UI's view of the Rust engine.
///
/// The UI never touches the filesystem itself; every scan, measurement and
/// history query goes through this interface. Tests substitute a fake.
abstract interface class ProhoriEngine {
  EngineInfo get info;
  int get defaultConcurrency;

  /// Starts a read-only scan. Emits `started`, `progress`* and then
  /// `completed` or `failed`. Root validation errors arrive as stream errors.
  Stream<ScanEvent> startScan(ScanRequest request);

  /// Requests cancellation. Returns false if the scan is not running.
  bool cancelScan(int sessionId);

  Future<List<ScanSessionDto>> listScans({int limit = 20});

  Future<ScanReportDto> loadScan(int sessionId);

  /// Detects supported tools, classifies and measures their data. Read-only.
  /// Emits `started`, `progress`* and then `completed` or `failed`.
  Stream<DiscoveryEvent> startDiscovery();

  bool cancelDiscovery(int runId);

  /// Most recent completed discovery, or null if none has completed.
  Future<DiscoveryReportDto?> latestDiscovery();

  /// Builds a fresh, read-only cleanup preview from live detection.
  Future<CleanupPreviewDto> prepareCleanupPreview();

  /// Validates the approval (errors arrive as a stream error, nothing moved)
  /// and moves approved items to quarantine. Emits `started`,
  /// `itemFinished` per item, then `completed`.
  Stream<CleanupEvent> executeCleanup({
    required int previewId,
    required List<int> itemIds,
    required List<int> acknowledgedIds,
    required bool understandsQuarantineIsNotBackup,
  });

  bool cancelCleanup(int operationId);

  Future<List<QuarantineItemDto>> listQuarantine();

  Future<List<ItemOutcomeDto>> restoreQuarantined(
    List<int> itemIds,
    RestoreConflictPolicyDto onConflict,
  );

  /// [confirmation] must be exactly `DELETE`.
  Future<List<ItemOutcomeDto>> purgeQuarantined(
    List<int> itemIds,
    String confirmation,
  );

  /// Read-only `docker system df` through Docker's own CLI. Never throws for
  /// "not installed" or "daemon not running"; see [DockerUsageDto.message].
  Future<DockerUsageDto> dockerDiskUsage();

  /// Measured history only (completed runs).
  Future<StorageHistoryDto> storageHistory({int limit = 100});

  /// Markdown report from stored data. [redact] removes every path and name.
  Future<String> buildReport({required bool redact});

  Future<ScheduleDto> getSchedule();

  Future<ScheduleDto> setSchedule({
    required int detectionIntervalHours,
    required List<String> scanRoots,
  });

  Future<List<UserRuleDto>> listUserRules();

  /// Throws with a reason when a review rule is unsafe.
  Future<UserRuleDto> addUserRule({
    required String path,
    required UserRuleKindDto kind,
    required String note,
  });

  Future<void> deleteUserRule(int id);
}
