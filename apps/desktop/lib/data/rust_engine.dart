import 'dart:io';
import 'dart:typed_data' hide Int64List;

import 'package:flutter_rust_bridge/flutter_rust_bridge.dart' show Int64List;

import 'package:path_provider/path_provider.dart';

import '../src/rust/api/automation.dart' as automation;
import '../src/rust/api/cleanup.dart' as cleanup;
import '../src/rust/api/discovery.dart' as discovery;
import '../src/rust/api/docker.dart' as docker;
import '../src/rust/api/insights.dart' as insights;
import '../src/rust/api/rules.dart' as rules;
import '../src/rust/api/scan.dart' as api;
import '../src/rust/frb_generated.dart';
import 'engine.dart';

/// [ProhoriEngine] backed by the Rust core via flutter_rust_bridge.
class RustEngine implements ProhoriEngine {
  RustEngine._(this.info, this.defaultConcurrency);

  @override
  final EngineInfo info;

  @override
  final int defaultConcurrency;

  /// Loads the native library and opens the metadata database in the
  /// per-user application support directory.
  static Future<RustEngine> start({Directory? dataDir}) async {
    await RustLib.init();
    final dir = dataDir ?? await getApplicationSupportDirectory();
    final info = await api.initEngine(dataDir: dir.absolute.path);
    return RustEngine._(info, api.defaultScanConcurrency());
  }

  @override
  Stream<ScanEvent> startScan(ScanRequest request) =>
      api.startScan(request: request);

  @override
  bool cancelScan(int sessionId) => api.cancelScan(sessionId: sessionId);

  @override
  Future<List<ScanSessionDto>> listScans({int limit = 20}) =>
      api.listScans(limit: limit);

  @override
  Future<ScanReportDto> loadScan(int sessionId) =>
      api.loadScan(sessionId: sessionId);

  @override
  Stream<DiscoveryEvent> startDiscovery() => discovery.startDiscovery();

  @override
  bool cancelDiscovery(int runId) => discovery.cancelDiscovery(runId: runId);

  @override
  Future<DiscoveryReportDto?> latestDiscovery() => discovery.latestDiscovery();

  @override
  Future<CleanupPreviewDto> prepareCleanupPreview() =>
      cleanup.prepareCleanupPreview();

  @override
  Stream<CleanupEvent> executeCleanup({
    required int previewId,
    required List<int> itemIds,
    required List<int> acknowledgedIds,
    required bool understandsQuarantineIsNotBackup,
  }) => cleanup.executeCleanup(
    approval: cleanup.CleanupApprovalDto(
      previewId: previewId,
      itemIds: Uint32List.fromList(itemIds),
      acknowledgedIds: Uint32List.fromList(acknowledgedIds),
      understandsQuarantineIsNotBackup: understandsQuarantineIsNotBackup,
    ),
  );

  @override
  bool cancelCleanup(int operationId) =>
      cleanup.cancelCleanup(operationId: operationId);

  @override
  Future<List<QuarantineItemDto>> listQuarantine() => cleanup.listQuarantine();

  @override
  Future<List<ItemOutcomeDto>> restoreQuarantined(
    List<int> itemIds,
    RestoreConflictPolicyDto onConflict,
  ) => cleanup.restoreQuarantined(
    itemIds: Int64List.fromList(itemIds),
    onConflict: onConflict,
  );

  @override
  Future<List<ItemOutcomeDto>> purgeQuarantined(
    List<int> itemIds,
    String confirmation,
  ) => cleanup.purgeQuarantined(
    itemIds: Int64List.fromList(itemIds),
    confirmation: confirmation,
  );

  @override
  Future<DockerUsageDto> dockerDiskUsage() => docker.dockerDiskUsage();

  @override
  Future<StorageHistoryDto> storageHistory({int limit = 100}) =>
      insights.storageHistory(limit: limit);

  @override
  Future<String> buildReport({required bool redact}) =>
      insights.buildReport(redact: redact);

  @override
  Future<ScheduleDto> getSchedule() => automation.getSchedule();

  @override
  Future<ScheduleDto> setSchedule({
    required int detectionIntervalHours,
    required List<String> scanRoots,
  }) => automation.setSchedule(
    detectionIntervalHours: detectionIntervalHours,
    scanRoots: scanRoots,
  );

  @override
  Future<List<UserRuleDto>> listUserRules() => rules.listUserRules();

  @override
  Future<UserRuleDto> addUserRule({
    required String path,
    required UserRuleKindDto kind,
    required String note,
  }) => rules.addUserRule(path: path, kind: kind, note: note);

  @override
  Future<void> deleteUserRule(int id) => rules.deleteUserRule(id: id);
}
