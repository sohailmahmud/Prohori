import 'dart:io';

import 'package:path_provider/path_provider.dart';

import '../src/rust/api/discovery.dart' as discovery;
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
}
