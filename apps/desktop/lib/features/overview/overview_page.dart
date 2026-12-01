import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoIcons;
import 'package:material_ui/material_ui.dart';

import '../../core/format.dart';
import '../../core/status.dart';
import '../../core/widgets/common.dart';
import '../../data/engine.dart';
import '../applications/discovery_controller.dart';
import '../explorer/scan_controller.dart';
import '../insights/insights_controller.dart';

/// Dashboard. Shows only measured values from stored scans.
class OverviewPage extends StatelessWidget {
  const OverviewPage({
    super.key,
    required this.controller,
    required this.discovery,
    required this.insights,
    required this.onOpenScan,
    required this.onNewScan,
    required this.onOpenApplications,
  });

  final ScanController controller;
  final DiscoveryController discovery;
  final InsightsController insights;
  final VoidCallback onOpenApplications;
  final void Function(int sessionId) onOpenScan;
  final VoidCallback onNewScan;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: Listenable.merge([controller, discovery, insights]),
      builder: (context, _) {
        final c = controller;
        final latest = c.history
            .where((s) => s.status == ScanStatusDto.completed)
            .firstOrNull;
        return ToolbarPage(
          header: PageHeader(
            'Overview',
            subtitle: latest == null
                ? 'No completed scans yet.'
                : 'Latest completed scan: ${latest.rootPath} · ${formatTimestamp(latest.startedAtMs)}',
            trailing: FilledButton.icon(
              onPressed: onNewScan,
              icon: const Icon(CupertinoIcons.doc_text_search, size: 18),
              label: const Text('New scan'),
            ),
          ),
          child: ListView(
            padding: ToolbarPage.padding,
            children: [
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
                ],
              ),
              const SizedBox(height: 20),
              ..._toolStorage(context),
              const SizedBox(height: 24),
              const SectionHeader('Recent scans'),
              _history(context, c),
            ],
          ),
        );
      },
    );
  }

  List<Widget> _toolStorage(BuildContext context) {
    final t = Theme.of(context);
    final muted = t.textTheme.bodySmall?.copyWith(
      color: t.colorScheme.onSurfaceVariant,
    );
    final r = discovery.report;
    final reason = discovery.loaded
        ? 'run detection in Applications'
        : 'loading…';
    String? v(int Function(ClassificationTotalsDto) f) =>
        r == null ? null : formatBytes(f(r.totals));
    return [
      SectionHeader(
        'AI tool storage',
        subtitle: r == null
            ? 'Not yet detected.'
            : 'Data of ${countOf(r.apps.length, 'detected tool')} · ${formatTimestamp(r.startedAtMs)}'
                  '${insights.trendText == null ? '' : ' · ${insights.trendText}'}',
        trailing: TextButton(
          onPressed: onOpenApplications,
          child: const Text('Open Applications'),
        ),
      ),
      Wrap(
        spacing: 10,
        runSpacing: 10,
        children: [
          _metric(
            'Potentially reclaimable',
            v((t) => t.verifiedDisposable),
            reason,
          ),
          _metric('Needs review', v((t) => t.reviewRequired), reason),
          _metric('Protected', v((t) => t.protected), reason),
          _metric('Unknown', v((t) => t.unknown), reason),
        ],
      ),
      const SizedBox(height: 8),
      Text(
        'Covers only the data locations of detected tools, not folders you scan in Explorer. '
        '"Potentially reclaimable" counts only data the tool\'s own documentation describes '
        'as regenerated. Nothing changes until you approve a preview in Cleanup.',
        style: muted,
      ),
    ];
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
        icon: CupertinoIcons.exclamationmark_circle,
        title: 'Could not load history',
        body: c.historyError,
      );
    }
    if (c.history.isEmpty) {
      return const EmptyState(
        icon: CupertinoIcons.clock,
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
              leading: const Icon(CupertinoIcons.folder, size: 18),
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
