import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoIcons;
import 'package:material_ui/material_ui.dart';

import '../../core/errors.dart';
import '../../core/format.dart';
import '../../data/engine.dart';

/// Docker disk usage as reported by Docker's own CLI. Read-only, on request.
class DockerCard extends StatefulWidget {
  const DockerCard({super.key, required this.engine});
  final ProhoriEngine engine;

  @override
  State<DockerCard> createState() => _DockerCardState();
}

class _DockerCardState extends State<DockerCard> {
  DockerUsageDto? _usage;
  String? _error;
  bool _busy = false;

  Future<void> _check() async {
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final u = await widget.engine.dockerDiskUsage();
      if (mounted) setState(() => _usage = u);
    } catch (e) {
      if (mounted) setState(() => _error = describeError(e));
    }
    if (mounted) setState(() => _busy = false);
  }

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    final muted = t.textTheme.bodySmall?.copyWith(
      color: t.colorScheme.onSurfaceVariant,
    );
    final u = _usage;
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(14),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Expanded(child: Text('Docker', style: t.textTheme.titleMedium)),
                OutlinedButton.icon(
                  key: const Key('check-docker'),
                  onPressed: _busy ? null : _check,
                  icon: const Icon(CupertinoIcons.cube_box, size: 18),
                  label: Text(
                    u == null ? 'Check Docker disk usage' : 'Check again',
                  ),
                ),
              ],
            ),
            const SizedBox(height: 4),
            Text(
              'Runs `docker system df` through Docker\'s own CLI. Prohori never changes Docker storage '
              'and never touches Docker\'s internal folders.',
              style: muted,
            ),
            if (_busy)
              const Padding(
                padding: EdgeInsets.only(top: 10),
                child: LinearProgressIndicator(),
              ),
            if (_error != null)
              Text(_error!, style: TextStyle(color: t.colorScheme.error)),
            if (u != null && !u.available)
              Padding(
                padding: const EdgeInsets.only(top: 10),
                child: Text(
                  u.message ?? 'Docker could not be read.',
                  key: const Key('docker-message'),
                ),
              ),
            if (u != null && u.available) ...[
              const SizedBox(height: 10),
              Table(
                key: const Key('docker-table'),
                columnWidths: const {0: FlexColumnWidth(2)},
                children: [
                  _row(context, [
                    'Type',
                    'Total',
                    'Active',
                    'Size',
                    'Reclaimable',
                  ], header: true),
                  for (final r in u.rows)
                    _row(context, [
                      r.kind,
                      r.total,
                      r.active,
                      r.size,
                      r.reclaimable,
                    ]),
                ],
              ),
              const SizedBox(height: 8),
              Text(
                'Figures as reported by Docker at ${formatTimestamp(u.checkedAtMs)}. To reclaim space, use '
                '`docker system prune` yourself: it removes unused containers, networks, images and build '
                'cache, and volumes only with --volumes.',
                style: muted,
              ),
              SelectableText(
                'Source: ${u.sourceUrl} · ${u.pruneDocUrl}',
                style: muted,
              ),
            ],
          ],
        ),
      ),
    );
  }

  TableRow _row(
    BuildContext context,
    List<String> cells, {
    bool header = false,
  }) => TableRow(
    children: [
      for (final c in cells)
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 4),
          child: Text(
            c,
            style: header ? const TextStyle(fontWeight: FontWeight.w600) : null,
          ),
        ),
    ],
  );
}
