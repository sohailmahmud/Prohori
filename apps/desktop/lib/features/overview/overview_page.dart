import 'package:material_ui/material_ui.dart';

import '../../core/format.dart';
import '../../core/status.dart';
import '../../core/widgets/common.dart';
import '../../data/engine.dart';
import '../explorer/scan_controller.dart';

/// Dashboard. Shows only measured values from stored scans.
class OverviewPage extends StatelessWidget {
  const OverviewPage({
    super.key,
    required this.controller,
    required this.onOpenScan,
    required this.onNewScan,
  });

  final ScanController controller;
  final void Function(int sessionId) onOpenScan;
  final VoidCallback onNewScan;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final c = controller;
        final latest = c.history
            .where((s) => s.status == ScanStatusDto.completed)
            .firstOrNull;
        return ListView(
          padding: const EdgeInsets.all(20),
          children: [
            SectionHeader(
              'Overview',
              subtitle: latest == null
                  ? 'No completed scans yet.'
                  : 'Latest completed scan: ${latest.rootPath} · ${formatTimestamp(latest.startedAtMs)}',
              trailing: FilledButton.icon(
                onPressed: onNewScan,
                icon: const Icon(Icons.manage_search, size: 18),
                label: const Text('New scan'),
              ),
            ),
            Wrap(
              spacing: 10,
              runSpacing: 10,
              children: [
                _metric(
                  'Storage analysed',
                  latest == null
                      ? null
                      : formatBytes(latest.totals.logicalBytes),
                  'run a scan to measure',
                ),
                _metric(
                  'Files',
                  latest == null ? null : formatCount(latest.totals.files),
                  'run a scan to measure',
                ),
                _metric(
                  'Potentially reclaimable',
                  null,
                  'needs detectors (Phase 2)',
                ),
                _metric('Protected', null, 'needs detectors (Phase 2)'),
                _metric('Unknown', null, 'needs detectors (Phase 2)'),
              ],
            ),
            const SizedBox(height: 8),
            Text(
              'Prohori does not yet classify data. Until verified detectors exist, all scanned '
              'storage is treated as unknown and nothing is offered for cleanup.',
              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                color: Theme.of(context).colorScheme.onSurfaceVariant,
              ),
            ),
            const SizedBox(height: 24),
            const SectionHeader('Recent scans'),
            _history(context, c),
          ],
        );
      },
    );
  }

  Widget _metric(String label, String? value, String reason) => SizedBox(
    width: 210,
    child: Metric(label: label, value: value, unavailableReason: reason),
  );

  Widget _history(BuildContext context, ScanController c) {
    if (!c.historyLoaded) {
      return const Padding(
        padding: EdgeInsets.all(24),
        child: Center(child: CircularProgressIndicator()),
      );
    }
    if (c.historyError != null) {
      return EmptyState(
        icon: Icons.error_outline,
        title: 'Could not load history',
        body: c.historyError,
      );
    }
    if (c.history.isEmpty) {
      return const EmptyState(
        icon: Icons.history,
        title: 'No scans yet',
        body: 'Scan history is stored locally on this computer.',
      );
    }
    return Card(
      child: Column(
        children: [
          for (final s in c.history)
            ListTile(
              dense: true,
              leading: const Icon(Icons.folder_outlined, size: 18),
              title: Text(
                s.rootPath,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
              subtitle: Text(
                '${formatTimestamp(s.startedAtMs)} · ${formatBytes(s.totals.logicalBytes)} · '
                '${countOf(s.totals.files, 'file')}',
              ),
              trailing: statusChip(context, s.status),
              enabled:
                  s.status == ScanStatusDto.completed ||
                  s.status == ScanStatusDto.cancelled,
              onTap: () => onOpenScan(s.id),
            ),
        ],
      ),
    );
  }
}
