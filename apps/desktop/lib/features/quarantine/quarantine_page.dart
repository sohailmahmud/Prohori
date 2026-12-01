import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoIcons;
import 'package:material_ui/material_ui.dart';

import '../../app/theme.dart';
import '../../core/format.dart';
import '../../core/paths.dart';
import '../../core/widgets/common.dart';
import '../../data/engine.dart';
import 'quarantine_controller.dart';

class QuarantinePage extends StatelessWidget {
  const QuarantinePage({
    super.key,
    required this.controller,
    this.quarantinePath,
  });
  final QuarantineController controller;
  final String? quarantinePath;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final c = controller;
        final t = Theme.of(context);
        final muted = t.textTheme.bodySmall?.copyWith(
          color: t.colorScheme.onSurfaceVariant,
        );
        return ToolbarPage(
          header: PageHeader(
            'Quarantine',
            subtitle:
                '${formatBytes(c.totalBytes)} held'
                '${quarantinePath == null ? '' : ' in ${tildePath(quarantinePath!)}'}',
            trailing: Wrap(
              spacing: 8,
              children: [
                OutlinedButton.icon(
                  key: const Key('restore-selected'),
                  onPressed: c.selected.isEmpty || c.busy
                      ? null
                      : () => _restore(context),
                  icon: const Icon(
                    CupertinoIcons.arrow_counterclockwise,
                    size: 18,
                  ),
                  label: const Text('Restore'),
                ),
                OutlinedButton.icon(
                  key: const Key('purge-selected'),
                  style: OutlinedButton.styleFrom(
                    foregroundColor: t.colorScheme.error,
                  ),
                  onPressed: c.selected.isEmpty || c.busy
                      ? null
                      : () => _purge(context),
                  icon: const Icon(CupertinoIcons.trash, size: 18),
                  label: const Text('Delete permanently…'),
                ),
              ],
            ),
          ),
          child: ListView(
            padding: ToolbarPage.padding,
            children: [
              Card(
                child: Padding(
                  padding: const EdgeInsets.all(12),
                  child: Row(
                    children: [
                      Icon(
                        CupertinoIcons.exclamationmark_triangle,
                        color: t.colorScheme.tertiary,
                      ),
                      const SizedBox(width: 10),
                      const Expanded(
                        child: Text(
                          'Quarantine is not a backup. Items stay here until you restore or delete them; '
                          'Prohori never deletes them on its own. They still use disk space.',
                        ),
                      ),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 12),
              if (c.busy) const LinearProgressIndicator(),
              if (c.error != null)
                Text(c.error!, style: TextStyle(color: t.colorScheme.error)),
              for (final o in c.lastOutcomes)
                Text(
                  '${o.success ? '✓' : '•'} ${o.message}',
                  style: TextStyle(
                    color: o.success
                        ? t.colorScheme.primary
                        : t.colorScheme.tertiary,
                  ),
                ),
              const SizedBox(height: 8),
              if (!c.loaded)
                const Center(
                  child: Padding(
                    padding: EdgeInsets.all(24),
                    child: CircularProgressIndicator(),
                  ),
                )
              else if (c.items.isEmpty)
                const EmptyState(
                  icon: CupertinoIcons.archivebox,
                  title: 'Quarantine is empty',
                  body: 'Items you approve in the Cleanup Center are moved here and can be restored.',
                )
              else
                Card(
                  child: Column(
                    children: separated(indent: 56, [
                      for (final i in c.items)
                        CheckboxListTile(
                          key: Key('q-${i.id}'),
                          controlAffinity: ListTileControlAffinity.leading,
                          value: c.selected.contains(i.id),
                          onChanged: c.busy
                              ? null
                              : (v) => c.setSelected(i.id, v ?? false),
                          title: Row(
                            children: [
                              Expanded(
                                child: Text(
                                  tildePath(i.originalPath),
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                ),
                              ),
                              if (i.state ==
                                  CleanupItemStateDto.recoveryRequired)
                                StatusChip(
                                  label: 'Needs attention',
                                  color: t.colorScheme.error,
                                ),
                              const SizedBox(width: 12),
                              Text(formatBytes(i.logicalBytes)),
                            ],
                          ),
                          subtitle: Text(
                            [
                              i.appName,
                              if (i.quarantinedAtMs != null)
                                'quarantined ${formatTimestamp(i.quarantinedAtMs!)}',
                              countOf(i.fileCount, 'file'),
                              if (i.state ==
                                      CleanupItemStateDto.recoveryRequired &&
                                  i.detail != null)
                                i.detail!,
                            ].join(' · '),
                            style: muted,
                          ),
                        ),
                    ]),
                  ),
                ),
            ],
          ),
        );
      },
    );
  }

  Future<void> _restore(BuildContext context) async {
    final policy = await showSheet<RestoreConflictPolicyDto>(
      context: context,
      builder: (_) => const _RestoreDialog(),
    );
    if (policy != null) await controller.restore(policy);
  }

  Future<void> _purge(BuildContext context) async {
    final ok = await showSheet<String>(
      context: context,
      builder: (_) => _PurgeDialog(count: controller.selected.length),
    );
    if (ok != null) await controller.purge(ok);
  }
}

class _RestoreDialog extends StatefulWidget {
  const _RestoreDialog();
  @override
  State<_RestoreDialog> createState() => _RestoreDialogState();
}

class _RestoreDialogState extends State<_RestoreDialog> {
  RestoreConflictPolicyDto _policy = RestoreConflictPolicyDto.skip;

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Restore selected items'),
      content: SizedBox(
        width: 480,
        child: RadioGroup<RestoreConflictPolicyDto>(
          groupValue: _policy,
          onChanged: (v) => setState(() => _policy = v ?? _policy),
          child: const Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                'Nothing is ever overwritten. If something now exists at an original location:',
              ),
              RadioListTile(
                value: RestoreConflictPolicyDto.skip,
                title: Text('Keep that item in quarantine'),
              ),
              RadioListTile(
                value: RestoreConflictPolicyDto.restoreAlongside,
                title: Text('Restore it next to the original under a new name'),
              ),
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Cancel'),
        ),
        FilledButton(
          key: const Key('confirm-restore'),
          onPressed: () => Navigator.pop(context, _policy),
          child: const Text('Restore'),
        ),
      ],
    );
  }
}

class _PurgeDialog extends StatefulWidget {
  const _PurgeDialog({required this.count});
  final int count;
  @override
  State<_PurgeDialog> createState() => _PurgeDialogState();
}

class _PurgeDialogState extends State<_PurgeDialog> {
  final _text = TextEditingController();

  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final ok = _text.text == 'DELETE';
    return AlertDialog(
      title: Text('Permanently delete ${countOf(widget.count, 'item')}?'),
      content: SizedBox(
        width: 480,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              'This cannot be undone. Prohori cannot recover permanently deleted items.',
            ),
            const SizedBox(height: 12),
            const Text('Type DELETE to confirm.'),
            TextField(
              key: const Key('purge-confirmation'),
              controller: _text,
              autofocus: true,
              onChanged: (_) => setState(() {}),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Cancel'),
        ),
        FilledButton(
          key: const Key('confirm-purge'),
          style: destructiveButtonStyle(),
          onPressed: ok ? () => Navigator.pop(context, _text.text) : null,
          child: const Text('Delete permanently'),
        ),
      ],
    );
  }
}
