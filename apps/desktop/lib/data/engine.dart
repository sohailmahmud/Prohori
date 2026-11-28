import '../src/rust/api/scan.dart';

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
}
