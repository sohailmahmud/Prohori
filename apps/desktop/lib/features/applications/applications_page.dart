import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoIcons;
import 'package:material_ui/material_ui.dart';

import '../../core/format.dart';
import '../../core/paths.dart';
import '../../core/status.dart';
import '../../core/widgets/common.dart';
import '../../data/engine.dart';
import 'classification_bar.dart';
import 'docker_card.dart';
import 'discovery_controller.dart';

class ApplicationsPage extends StatelessWidget {
  const ApplicationsPage({super.key, required this.controller});

  final DiscoveryController controller;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final c = controller;
        return ListView(
          padding: const EdgeInsets.fromLTRB(28, 26, 28, 28),
          children: [
            PageHeader(
              'Applications',
              subtitle:
                  'Finds AI coding tools and developer caches in their standard locations and '
                  'explains what each stores. Read-only: nothing is changed.',
              trailing: c.isBusy
                  ? OutlinedButton(
                      key: const Key('cancel-discovery'),
                      onPressed: c.phase == DiscoveryPhase.running
                          ? c.cancel
                          : null,
                      child: Text(
                        c.phase == DiscoveryPhase.cancelling
                            ? 'Cancelling…'
                            : 'Cancel',
                      ),
                    )
                  : FilledButton.icon(
                      key: const Key('start-discovery'),
                      onPressed: c.start,
                      icon: const Icon(CupertinoIcons.scope, size: 18),
                      label: Text(
                        c.report == null
                            ? 'Detect applications'
                            : 'Detect again',
                      ),
                    ),
            ),
            if (c.isBusy) _progress(context, c),
            if (c.error != null)
              _banner(
                context,
                CupertinoIcons.exclamationmark_circle,
                c.error!,
                Theme.of(context).colorScheme.error,
              ),
            if (c.warning != null)
              _banner(context, CupertinoIcons.info_circle, c.warning!, null),
            const SizedBox(height: 8),
            ..._body(context, c),
            const SizedBox(height: 12),
            DockerCard(engine: c.engine),
          ],
        );
      },
    );
  }

  Widget _progress(BuildContext context, DiscoveryController c) {
    final t = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.only(bottom: 12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          LinearProgressIndicator(value: c.total > 0 ? c.done / c.total : null),
          const SizedBox(height: 6),
          Text(
            c.total > 0
                ? 'Measuring ${c.done + 1 > c.total ? c.total : c.done + 1} of ${c.total}: '
                      '${c.currentPath == null ? '' : tildePath(c.currentPath!)}'
                : 'Looking for supported tools…',
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: t.textTheme.bodySmall?.copyWith(
              color: t.colorScheme.onSurfaceVariant,
            ),
          ),
        ],
      ),
    );
  }

  Widget _banner(
    BuildContext context,
    IconData icon,
    String text,
    Color? color,
  ) => Padding(
    padding: const EdgeInsets.only(bottom: 8),
    child: Row(
      children: [
        Icon(icon, size: 18, color: color),
        const SizedBox(width: 8),
        Expanded(
          child: Text(text, style: TextStyle(color: color)),
        ),
      ],
    ),
  );

  List<Widget> _body(BuildContext context, DiscoveryController c) {
    if (!c.loaded) {
      return const [
        Padding(
          padding: EdgeInsets.all(24),
          child: Center(child: CircularProgressIndicator()),
        ),
      ];
    }
    final r = c.report;
    if (r == null) {
      return [
        if (!c.isBusy)
          const EmptyState(
            icon: CupertinoIcons.scope,
            title: 'Detection has not run yet',
            body:
                'Prohori looks only in the documented or reported data locations of supported tools, '
                'reads directory listings and sizes, and never opens file contents.',
          ),
      ];
    }
    if (r.apps.isEmpty) {
      return const [
        EmptyState(
          icon: CupertinoIcons.search,
          title: 'No supported tools found',
          body: 'None of the standard locations for Claude Code, Cursor or OpenAI Codex exist for this user.',
        ),
      ];
    }
    final t = Theme.of(context);
    return [
      Card(
        child: Padding(
          padding: const EdgeInsets.all(14),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                '${formatBytes(r.totals.total)} across ${countOf(r.apps.length, 'tool')}',
                style: t.textTheme.titleMedium,
              ),
              Text(
                'Detected ${formatTimestamp(r.startedAtMs)} · ${formatDuration(r.durationMs)}',
                style: t.textTheme.bodySmall?.copyWith(
                  color: t.colorScheme.onSurfaceVariant,
                ),
              ),
              const SizedBox(height: 10),
              ClassificationBar(totals: r.totals),
              const SizedBox(height: 8),
              Text(
                'Classifications explain what each location is. Cleanup offers only "Verified disposable" '
                'items and low-risk "Needs review" items you acknowledge; protected and unknown data never.',
                style: t.textTheme.bodySmall?.copyWith(
                  color: t.colorScheme.onSurfaceVariant,
                ),
              ),
            ],
          ),
        ),
      ),
      const SizedBox(height: 16),
      for (final app in r.apps) ...[
        AppCard(app: app),
        const SizedBox(height: 12),
      ],
    ];
  }
}

class AppCard extends StatelessWidget {
  const AppCard({super.key, required this.app});
  final DiscoveredAppDto app;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    final muted = t.textTheme.bodySmall?.copyWith(
      color: t.colorScheme.onSurfaceVariant,
    );
    final resources = [...app.resources]
      ..sort((a, b) => b.logicalBytes.compareTo(a.logicalBytes));
    return Card(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(14, 14, 14, 6),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Expanded(
                  child: Text(app.displayName, style: t.textTheme.titleMedium),
                ),
                Text(
                  formatBytes(app.totals.total),
                  style: t.textTheme.titleMedium,
                ),
              ],
            ),
            const SizedBox(height: 2),
            Text(
              [
                confidenceLabel(app.confidence),
                'detector ${app.detectorVersion}',
                if (app.appVersions.isNotEmpty)
                  'versions ${app.appVersions.join(', ')}',
              ].join(' · '),
              style: muted,
            ),
            const SizedBox(height: 10),
            ClassificationBar(totals: app.totals),
            for (final n in app.notes)
              Padding(
                padding: const EdgeInsets.only(top: 4),
                child: Text('• $n', style: muted),
              ),
            const SizedBox(height: 4),
            ExpansionTile(
              tilePadding: EdgeInsets.zero,
              title: Text(
                'Locations checked (${app.locations.length})',
                style: t.textTheme.labelLarge,
              ),
              children: [
                for (final l in app.locations)
                  ListTile(
                    dense: true,
                    contentPadding: EdgeInsets.zero,
                    leading: Icon(switch (l.status) {
                      LocationStatusDto.present =>
                        CupertinoIcons.checkmark_circle,
                      LocationStatusDto.missing => CupertinoIcons.minus_circle,
                      LocationStatusDto.notInspected =>
                        CupertinoIcons.xmark_circle,
                      LocationStatusDto.inaccessible => CupertinoIcons.lock,
                    }, size: 18),
                    title: Text(l.label),
                    subtitle: SelectableText(
                      '${tildePath(l.path)}  ·  ${switch (l.status) {
                        LocationStatusDto.present => 'present',
                        LocationStatusDto.missing => 'not present',
                        LocationStatusDto.notInspected => 'not inspected${l.detail == null ? '' : ' (${l.detail})'}',
                        LocationStatusDto.inaccessible => 'inaccessible${l.detail == null ? '' : ' (${l.detail})'}',
                      }}',
                    ),
                  ),
              ],
            ),
            ExpansionTile(
              key: Key('resources-${app.detectorId}'),
              tilePadding: EdgeInsets.zero,
              initiallyExpanded: true,
              title: Text(
                'What it stores (${resources.length})',
                style: t.textTheme.labelLarge,
              ),
              children: separated(indent: 30, [
                for (final r in resources) ResourceRow(resource: r),
              ]),
            ),
          ],
        ),
      ),
    );
  }
}

class ResourceRow extends StatelessWidget {
  const ResourceRow({super.key, required this.resource});
  final ResourceDto resource;

  @override
  Widget build(BuildContext context) {
    final r = resource;
    final t = Theme.of(context);
    final muted = t.textTheme.bodySmall?.copyWith(
      color: t.colorScheme.onSurfaceVariant,
    );
    final name = r.path.split(RegExp(r'[/\\]')).last;
    return ExpansionTile(
      tilePadding: EdgeInsets.zero,
      dense: true,
      leading: Icon(switch (r.kind) {
        EntryKindDto.directory => CupertinoIcons.folder,
        EntryKindDto.file => CupertinoIcons.doc,
        EntryKindDto.symlink => CupertinoIcons.link,
        EntryKindDto.other => CupertinoIcons.question_circle,
      }, size: 18),
      title: Row(
        children: [
          Expanded(
            child: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis),
          ),
          classificationChip(context, r.classification),
          const SizedBox(width: 12),
          SizedBox(
            width: 96,
            child: Text(
              r.measuredComplete
                  ? formatBytes(r.logicalBytes)
                  : '${formatBytes(r.logicalBytes)}*',
              textAlign: TextAlign.end,
              style: const TextStyle(
                fontFeatures: [FontFeature.tabularFigures()],
              ),
            ),
          ),
        ],
      ),
      subtitle: Text(
        r.evidenceSummary,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: muted,
      ),
      childrenPadding: const EdgeInsets.only(left: 40, bottom: 10, right: 8),
      expandedCrossAxisAlignment: CrossAxisAlignment.start,
      children: [
        SelectableText(tildePath(r.path), style: t.textTheme.bodySmall),
        const SizedBox(height: 6),
        Text(r.evidenceSummary),
        const SizedBox(height: 6),
        Text(
          '${evidenceLabel(r.evidenceKind)} · ${confidenceLabel(r.confidence)} · '
          'risk ${r.risk.name} · ${countOf(r.fileCount, 'file')}',
          style: muted,
        ),
        if (r.sourceUrl != null)
          SelectableText('Source: ${r.sourceUrl}', style: muted),
        if (!r.measuredComplete)
          Text(
            '* Partially measured (unreadable entries or cancelled).',
            style: muted,
          ),
        for (final n in r.policyNotes)
          Padding(
            padding: const EdgeInsets.only(top: 4),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Icon(
                  CupertinoIcons.shield,
                  size: 14,
                  color: t.colorScheme.primary,
                ),
                const SizedBox(width: 6),
                Expanded(child: Text(n, style: t.textTheme.bodySmall)),
              ],
            ),
          ),
      ],
    );
  }
}
