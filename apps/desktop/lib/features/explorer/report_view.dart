import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoIcons;
import 'package:material_ui/material_ui.dart';

import '../../app/theme.dart';
import '../../core/format.dart';
import '../../core/status.dart';
import '../../core/widgets/common.dart';
import '../../data/engine.dart';

/// Read-only presentation of a measured scan report.
class ReportView extends StatelessWidget {
  const ReportView({
    super.key,
    required this.report,
    this.allocatedSupported = true,
  });

  final ScanReportDto report;
  final bool allocatedSupported;

  @override
  Widget build(BuildContext context) {
    final t = report.totals;
    final partial = report.status != ScanStatusDto.completed;
    return DefaultTabController(
      length: 4,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Expanded(
                child: SelectableText(
                  report.root,
                  style: Theme.of(context).textTheme.titleSmall,
                  maxLines: 1,
                ),
              ),
              statusChip(context, report.status),
            ],
          ),
          if (partial)
            Padding(
              padding: const EdgeInsets.only(top: 6),
              child: Text(
                'This scan did not finish. Figures cover only what was measured before it stopped.',
                style: Theme.of(context).textTheme.bodySmall,
              ),
            ),
          const SizedBox(height: 12),
          Wrap(
            spacing: 10,
            runSpacing: 10,
            children: [
              _m(
                'Logical size',
                formatBytes(t.logicalBytes),
                'sum of file sizes',
              ),
              SizedBox(
                width: 190,
                child: Metric(
                  label: 'On disk (allocated)',
                  value: t.allocatedBytes == null
                      ? null
                      : formatBytes(t.allocatedBytes!),
                  unavailableReason: 'not reported on this platform',
                ),
              ),
              _m(
                'Files',
                formatCount(t.files),
                t.hardlinkDuplicates > 0
                    ? countOf(t.hardlinkDuplicates, 'extra hard link')
                    : null,
              ),
              _m('Folders', formatCount(t.directories), null),
              _m(
                'Symlinks',
                formatCount(t.symlinks),
                'counted, never followed',
              ),
              _m('Issues', formatCount(t.issues), null),
              _m('Duration', formatDuration(report.durationMs), null),
            ],
          ),
          const SizedBox(height: 16),
          // A segmented control: raised selected segment on a recessed track.
          Align(
            alignment: Alignment.centerLeft,
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: Theme.of(context).colorScheme.surfaceContainerHigh,
                borderRadius: BorderRadius.circular(8),
              ),
              child: Padding(
                padding: const EdgeInsets.all(2),
                child: TabBar(
                  isScrollable: true,
                  tabAlignment: TabAlignment.start,
                  labelPadding: const EdgeInsets.symmetric(horizontal: 14),
                  tabs: [
                    const Tab(height: 28, text: 'Top-level folders'),
                    const Tab(height: 28, text: 'Largest folders'),
                    const Tab(height: 28, text: 'Largest files'),
                    Tab(height: 28, text: 'Issues (${t.issues})'),
                  ],
                ),
              ),
            ),
          ),
          const SizedBox(height: 8),
          Expanded(
            child: TabBarView(
              children: [
                _EntryList(
                  root: report.root,
                  entries: report.rootChildren,
                  empty: 'No subfolders in the scanned folder.',
                  icon: CupertinoIcons.folder,
                ),
                _EntryList(
                  root: report.root,
                  entries: report.topDirs,
                  empty: 'No subfolders were measured.',
                  icon: CupertinoIcons.folder,
                ),
                _EntryList(
                  root: report.root,
                  entries: report.topFiles,
                  empty: 'No files were found.',
                  icon: CupertinoIcons.doc,
                ),
                _IssueList(report: report),
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _m(String label, String value, String? caption) => SizedBox(
    width: 190,
    child: Metric(label: label, value: value, caption: caption),
  );
}

class _EntryList extends StatelessWidget {
  const _EntryList({
    required this.root,
    required this.entries,
    required this.empty,
    required this.icon,
  });
  final String root;
  final List<EntrySummaryDto> entries;
  final String empty;
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    if (entries.isEmpty) {
      return EmptyState(icon: CupertinoIcons.tray, title: empty);
    }
    final max = entries.first.logicalBytes;
    final t = Theme.of(context);
    final head = t.textTheme.labelMedium?.copyWith(
      color: t.colorScheme.onSurfaceVariant,
    );
    final showFiles = entries.any((e) => e.kind == EntryKindDto.directory);
    // A macOS table: column headers, then rows on alternating backgrounds.
    return Card(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          ExcludeSemantics(
            child: Padding(
              padding: const EdgeInsets.fromLTRB(14, 8, 14, 6),
              child: Row(
                children: [
                  Expanded(child: Text('Name', style: head)),
                  const SizedBox(width: _barWidth + 16),
                  SizedBox(
                    width: 90,
                    child: Text('Size', style: head, textAlign: TextAlign.end),
                  ),
                  if (showFiles)
                    SizedBox(
                      width: 90,
                      child: Text(
                        'Files',
                        style: head,
                        textAlign: TextAlign.end,
                      ),
                    ),
                ],
              ),
            ),
          ),
          const Divider(),
          Expanded(
            child: ListView.builder(
              itemCount: entries.length,
              itemBuilder: (context, i) {
                final e = entries[i];
                return Tooltip(
                  message: e.path,
                  child: _TableRow(
                    stripe: i.isOdd,
                    icon: icon,
                    label: relativeTo(root, e.path),
                    bytes: e.logicalBytes,
                    maxBytes: max,
                    incomplete: !e.complete,
                    files: e.kind == EntryKindDto.directory
                        ? formatCount(e.fileCount)
                        : null,
                    showFiles: showFiles,
                  ),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}

const double _barWidth = 180;

class _TableRow extends StatelessWidget {
  const _TableRow({
    required this.stripe,
    required this.icon,
    required this.label,
    required this.bytes,
    required this.maxBytes,
    required this.incomplete,
    required this.files,
    required this.showFiles,
  });
  final bool stripe;
  final IconData icon;
  final String label;
  final int bytes;
  final int maxBytes;
  final bool incomplete;
  final String? files;
  final bool showFiles;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    final dark = t.brightness == Brightness.dark;
    final fraction = maxBytes <= 0 ? 0.0 : (bytes / maxBytes).clamp(0.0, 1.0);
    final figures = t.textTheme.bodyMedium?.copyWith(
      fontFeatures: const [FontFeature.tabularFigures()],
    );
    return Semantics(
      label:
          '$label, ${formatBytes(bytes)}${incomplete ? ', partially measured' : ''}'
          '${files == null ? '' : ', $files files'}',
      excludeSemantics: true,
      child: Container(
        height: 30,
        color: stripe
            ? (dark ? ProhoriColors.stripeDark : ProhoriColors.stripeLight)
            : null,
        padding: const EdgeInsets.symmetric(horizontal: 14),
        child: Row(
          children: [
            Icon(icon, size: 15, color: t.colorScheme.primary),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: t.textTheme.bodyMedium,
              ),
            ),
            const SizedBox(width: 16),
            SizedBox(
              width: _barWidth,
              child: ClipRRect(
                borderRadius: BorderRadius.circular(2),
                child: LinearProgressIndicator(value: fraction, minHeight: 5),
              ),
            ),
            SizedBox(
              width: 90,
              child: Text(
                formatBytes(bytes),
                textAlign: TextAlign.end,
                style: figures,
              ),
            ),
            if (showFiles)
              SizedBox(
                width: 90,
                child: Text(
                  incomplete ? 'partial' : (files ?? '—'),
                  textAlign: TextAlign.end,
                  style: figures?.copyWith(
                    color: incomplete
                        ? t.colorScheme.tertiary
                        : t.colorScheme.onSurfaceVariant,
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _IssueList extends StatelessWidget {
  const _IssueList({required this.report});
  final ScanReportDto report;

  @override
  Widget build(BuildContext context) {
    final issues = report.issues;
    if (issues.isEmpty) {
      return const EmptyState(
        icon: CupertinoIcons.checkmark_circle,
        title: 'No issues',
        body: 'Every entry inside the scan boundary was measured.',
      );
    }
    final hidden = report.totals.issues - issues.length;
    return ListView.separated(
      padding: const EdgeInsets.symmetric(vertical: 8),
      itemCount: issues.length + (hidden > 0 ? 1 : 0),
      separatorBuilder: (_, _) => const Divider(),
      itemBuilder: (context, i) {
        if (i == issues.length) {
          return ListTile(
            dense: true,
            title: Text(
              '${formatCount(hidden)} more issues were counted but not listed.',
            ),
          );
        }
        final x = issues[i];
        return ListTile(
          dense: true,
          leading: Icon(
            x.kind == IssueKindDto.permissionDenied
                ? CupertinoIcons.lock
                : CupertinoIcons.info_circle,
            size: 18,
          ),
          title: Text(issueLabel(x.kind)),
          subtitle: SelectableText(
            '${relativeTo(report.root, x.path)}\n${x.message}',
          ),
        );
      },
    );
  }
}
