import 'package:flutter/services.dart';
import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoIcons;
import 'package:material_ui/material_ui.dart';

import '../../core/format.dart';
import '../../core/paths.dart';
import '../../core/status.dart';
import '../../core/widgets/common.dart';
import '../../data/engine.dart';
import '../applications/classification_bar.dart';
import 'history_chart.dart';
import 'insights_controller.dart';

class InsightsPage extends StatefulWidget {
  const InsightsPage({super.key, required this.controller});
  final InsightsController controller;

  @override
  State<InsightsPage> createState() => _InsightsPageState();
}

class _InsightsPageState extends State<InsightsPage> {
  bool _showTable = false;

  Future<void> _copy(bool redact) async {
    final messenger = ScaffoldMessenger.of(context);
    try {
      final text = await widget.controller.report(redact: redact);
      await Clipboard.setData(ClipboardData(text: text));
      messenger.showSnackBar(
        SnackBar(
          content: Text(
            redact ? 'Redacted report copied (no paths or folder names).' : 'Report copied. It includes paths, with your home folder shown as ~.',
          ),
        ),
      );
    } catch (e) {
      messenger.showSnackBar(
        SnackBar(content: Text('Could not build the report: $e')),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: widget.controller,
      builder: (context, _) {
        final c = widget.controller;
        final h = c.history;
        return ToolbarPage(
          header: PageHeader(
            'Insights',
            subtitle:
                'Measured history from completed detections and folder scans.',
            trailing: Wrap(
              spacing: 8,
              children: [
                OutlinedButton.icon(
                  key: const Key('copy-report'),
                  onPressed: () => _copy(false),
                  icon: const Icon(CupertinoIcons.doc_on_clipboard, size: 18),
                  label: const Text('Copy report'),
                ),
                OutlinedButton.icon(
                  key: const Key('copy-redacted'),
                  onPressed: () => _copy(true),
                  icon: const Icon(CupertinoIcons.eye_slash, size: 18),
                  label: const Text('Copy redacted report'),
                ),
              ],
            ),
          ),
          child: ListView(
            padding: ToolbarPage.padding,
            children: [
              if (!c.loaded)
                const Center(
                  child: Padding(
                    padding: EdgeInsets.all(24),
                    child: CircularProgressIndicator(),
                  ),
                )
              else if (c.error != null)
                EmptyState(
                  icon: CupertinoIcons.exclamationmark_circle,
                  title: 'Could not load history',
                  body: c.error,
                )
              else ...[
                _detections(context, h!.detections),
                const SizedBox(height: 16),
                if (h.detections.length >= 2) ...[
                  _byTool(context, h.detections),
                  const SizedBox(height: 16),
                ],
                _folders(context, h.folders),
              ],
            ],
          ),
        );
      },
    );
  }

  Widget _detections(BuildContext context, List<HistoryPointDto> d) {
    final t = Theme.of(context);
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(14),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                Expanded(
                  child: Text(
                    'Tool storage over time',
                    style: t.textTheme.titleMedium,
                  ),
                ),
                if (d.length >= 2)
                  TextButton(
                    key: const Key('toggle-table'),
                    onPressed: () => setState(() => _showTable = !_showTable),
                    child: Text(_showTable ? 'Show chart' : 'Show table'),
                  ),
              ],
            ),
            const SizedBox(height: 8),
            if (d.length < 2)
              EmptyState(
                icon: CupertinoIcons.chart_bar,
                title: 'Not enough history yet',
                body: d.isEmpty
                    ? 'Trends appear after two completed detections. Run detection in Applications, or schedule it in Automation.'
                    : 'One detection so far (${formatBytes(d.first.totals.total)}). Trends appear after the second.',
              )
            else if (_showTable)
              _tableView(context, d)
            else
              HistoryChart(points: d),
          ],
        ),
      ),
    );
  }

  Widget _tableView(BuildContext context, List<HistoryPointDto> d) =>
      SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: DataTable(
          key: const Key('history-table'),
          columns: [
            const DataColumn(label: Text('Detected')),
            const DataColumn(label: Text('Total'), numeric: true),
            for (final c in classificationOrder)
              DataColumn(label: Text(classificationLabel(c)), numeric: true),
          ],
          rows: [
            for (final p in d.reversed)
              DataRow(
                cells: [
                  DataCell(Text(formatTimestamp(p.startedAtMs))),
                  DataCell(Text(formatBytes(p.totals.total))),
                  for (final c in classificationOrder)
                    DataCell(Text(formatBytes(bytesFor(p.totals, c)))),
                ],
              ),
          ],
        ),
      );

  Widget _byTool(BuildContext context, List<HistoryPointDto> d) {
    final t = Theme.of(context);
    final first = {for (final a in d.first.perApp) a.name: a.bytes};
    final last = {for (final a in d.last.perApp) a.name: a.bytes};
    final names = {...first.keys, ...last.keys}.toList()..sort();
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(14),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text('Change by tool', style: t.textTheme.titleMedium),
            Text(
              '${formatTimestamp(d.first.startedAtMs)} → ${formatTimestamp(d.last.startedAtMs)}',
              style: t.textTheme.bodySmall?.copyWith(
                color: t.colorScheme.onSurfaceVariant,
              ),
            ),
            DataTable(
              key: const Key('by-tool-table'),
              columns: const [
                DataColumn(label: Text('Tool')),
                DataColumn(label: Text('First'), numeric: true),
                DataColumn(label: Text('Latest'), numeric: true),
                DataColumn(label: Text('Change'), numeric: true),
              ],
              rows: [
                for (final n in names)
                  DataRow(
                    cells: [
                      DataCell(Text(n)),
                      DataCell(
                        Text(
                          first[n] == null
                              ? 'not detected'
                              : formatBytes(first[n]!),
                        ),
                      ),
                      DataCell(
                        Text(
                          last[n] == null
                              ? 'not detected'
                              : formatBytes(last[n]!),
                        ),
                      ),
                      DataCell(Text(_delta((last[n] ?? 0) - (first[n] ?? 0)))),
                    ],
                  ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  Widget _folders(BuildContext context, List<RootSeriesDto> folders) {
    final t = Theme.of(context);
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(14),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text('Scanned folders', style: t.textTheme.titleMedium),
            if (folders.isEmpty)
              const Padding(
                padding: EdgeInsets.only(top: 8),
                child: Text(
                  'No completed folder scans yet. Scan folders in Explorer, or schedule them in Automation.',
                ),
              )
            else
              DataTable(
                key: const Key('folders-table'),
                columns: const [
                  DataColumn(label: Text('Folder')),
                  DataColumn(label: Text('Scans'), numeric: true),
                  DataColumn(label: Text('Latest'), numeric: true),
                  DataColumn(label: Text('Change since first'), numeric: true),
                ],
                rows: [
                  for (final f in folders)
                    DataRow(
                      cells: [
                        DataCell(Text(tildePath(f.root))),
                        DataCell(Text('${f.points.length}')),
                        DataCell(Text(formatBytes(f.points.last.logicalBytes))),
                        DataCell(
                          Text(
                            f.points.length < 2
                                ? '—'
                                : _delta(
                                    f.points.last.logicalBytes -
                                        f.points.first.logicalBytes,
                                  ),
                          ),
                        ),
                      ],
                    ),
                ],
              ),
          ],
        ),
      ),
    );
  }

  static String _delta(int d) =>
      d == 0 ? 'no change' : '${d > 0 ? '+' : '−'}${formatBytes(d.abs())}';
}
